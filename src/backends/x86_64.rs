use std::{
    collections::HashMap,
    io::{self, Write},
};

use crate::frontend::instruction::Unary;
use crate::frontend::register::RegID as IReg;
use crate::{
    backends::x86_64::writer::{arg::Mem, nasm::Nasm},
    frontend::{
        block::BlockID,
        function::{CallConv, FunID},
        instruction::{ArgsID, Instr},
        module::Module,
        register::VarID,
        types::{ITy, Ty},
    },
    layout::Layout,
    target::{Arch, Os, Target},
    util::sort_set,
};
use writer::reg::*;

mod writer;

pub struct CodeGenX86_64<'a, O> {
    out: Nasm<O>,
    os: Option<Os>,
    module: &'a Module,
    regs: HashMap<IReg, Mem<'static>>,
    vars: HashMap<VarID, Mem<'static>>,
    rsp: i64,

    local_counter: u64,
    blocks: HashMap<BlockID, String>,

    in_fun: Option<FunID>,
}
impl<'a, O: Write> CodeGenX86_64<'a, O> {
    pub fn new(out: O, module: &'a Module) -> Self {
        let target = module.target();
        let os = match target {
            Target::Hosted(Arch::X86_64, os) => Some(os),
        };

        Self {
            out: Nasm::new(out),
            os,
            module,
            regs: HashMap::new(),
            vars: HashMap::new(),
            rsp: 0,

            local_counter: 0,
            blocks: HashMap::new(),

            in_fun: None,
        }
    }

    pub fn gen_code(mut self) -> io::Result<()> {
        self.out.default_rel()?;

        for fid in self.module.funs() {
            self.gen_fun(fid)?;
        }

        Ok(())
    }
    fn gen_fun(&mut self, fid: FunID) -> io::Result<()> {
        let Some(entry) = self.module[fid].entry_block else {
            return Ok(());
        };

        self.in_fun = Some(fid);
        self.init_new_fun();
        let fun = &self.module[fid];
        self.out.global(&fun.name)?;
        self.out.label(&fun.name)?;
        self.begin_fun()?;

        let entry_label = self.get_block_label(entry);
        self.out.jmp(&entry_label)?;

        for block in sort_set(&self.module[fid].blocks, |b| b.0) {
            self.gen_block(block)?;
        }

        self.in_fun = None;
        Ok(())
    }
    fn init_new_fun(&mut self) {
        self.regs.clear();
        self.vars.clear();
        self.rsp = 0;
    }
    fn begin_fun(&mut self) -> io::Result<()> {
        let fid = self.in_fun.unwrap();
        match self.module[fid].cc {
            CallConv::Simple => self.begin_fun_simple_cc()?,
            CallConv::C => todo!(),
            CallConv::SysVEntry => self.begin_fun_sysv_entry_cc()?,
        }
        Ok(())
    }
    fn alloc_vars_regs(&mut self) -> io::Result<()> {
        let fid = self.in_fun.unwrap();
        let mut layout = Layout::new(0, 16);
        let mut vars = Vec::new();
        let mut regs = Vec::new();

        for reg in sort_set(&self.module[fid].regs, |r| r.0) {
            if self.regs.contains_key(&reg) {
                continue;
            }
            let ty = self.module[reg].ty;
            let ty_layout = ty.layout(self.module);
            regs.push((reg, layout.extend(ty_layout)));
        }
        for var in sort_set(&self.module[fid].vars, |v| v.0) {
            let ty = self.module[var].ty;
            let ty_layout = ty.layout(self.module);
            vars.push((var, layout.extend(ty_layout)));
        }
        layout.pad_to_align();
        self.alloc(layout.size())?;

        for (var, offset) in vars {
            self.vars.insert(var, RBP.mem() + self.rsp + offset);
        }
        for (reg, offset) in regs {
            self.regs.insert(reg, RBP.mem() + self.rsp + offset);
        }

        Ok(())
    }

    fn get_simple_cc_staging_layout(&self, fid: FunID) -> (Layout, Vec<i64>) {
        let mut layout = Layout::new(0, 16);
        let ret = self.module[fid].ret.layout(self.module);
        layout.extend(ret);

        let mut offsets = Vec::new();
        for &param in &self.module[fid].params {
            let p_layout = self.module[param].ty.layout(self.module);
            let offset = layout.extend(p_layout);
            offsets.push(offset.try_into().unwrap());
        }

        layout.pad_to_align();
        (layout, offsets)
    }
    fn begin_fun_simple_cc(&mut self) -> io::Result<()> {
        self.out.push(RBP)?;
        self.out.mov(RBP, RSP)?;

        let fid = self.in_fun.unwrap();
        let (_, offsets) = self.get_simple_cc_staging_layout(fid);
        for (param, offset) in self.module[fid].params.iter().copied().zip(offsets) {
            self.regs.insert(param, RBP.mem() + 16 + offset);
        }

        self.alloc_vars_regs()?;

        Ok(())
    }
    fn gen_call_simple_cc(&mut self, dst: IReg, fun: FunID, args: ArgsID) -> io::Result<()> {
        let (layout, offsets) = self.get_simple_cc_staging_layout(fun);

        self.alloc(layout.size())?;
        for (arg, offset) in self.module[args].regs.iter().copied().zip(offsets) {
            let to = RBP.mem() + self.rsp + offset;
            let from = self.regs[&arg];
            let arg_layout = self.module[arg].ty.layout(self.module);
            self.memcpy(to, from, arg_layout)?;
        }

        let name = &self.module[fun].name;
        self.out.call(name)?;

        let to = self.regs[&dst];
        let from = RBP.mem() + self.rsp;
        let ret_layout = self.module[fun].ret.layout(self.module);
        self.memcpy(to, from, ret_layout)?;

        self.free(layout.size())?;

        Ok(())
    }
    fn gen_ret_simple_cc(&mut self, value: IReg) -> io::Result<()> {
        let to = RBP.mem() + 16;
        let from = self.regs[&value];
        let layout = self.module[value].ty.layout(self.module);
        self.memcpy(to, from, layout)?;
        self.out.mov(RSP, RBP)?;
        self.out.pop(RBP)?;
        self.out.ret()?;
        Ok(())
    }

    fn begin_fun_sysv_entry_cc(&mut self) -> io::Result<()> {
        self.out.mov(RBP, 0)?;
        self.out.push(RBP)?;
        self.out.push(RBP)?;
        self.out.mov(RBP, RSP)?;

        self.alloc_vars_regs()?;

        Ok(())
    }

    fn gen_block(&mut self, bid: BlockID) -> io::Result<()> {
        let label = self.get_block_label(bid);
        self.out.label(&label)?;

        for &instr in &self.module[bid].instrs {
            self.gen_instr(instr)?;
        }

        Ok(())
    }
    fn gen_instr(&mut self, instr: Instr) -> io::Result<()> {
        match instr {
            Instr::SetInt(dst, value) => self.gen_set_int(dst, value)?,
            Instr::Unary(Unary::Sext, dst, a) => self.gen_sext(dst, a)?,
            Instr::Call { dst, fun, args } => self.gen_call(dst, fun, args)?,
            Instr::Ret(value) => self.gen_ret(value)?,
            Instr::SyscallX64Linux(dst, call_num, args) => {
                self.gen_syscall_linux_x86_64(dst, call_num, args)?
            }
            or => todo!("cannot yet compile {or:?}"),
        }
        Ok(())
    }

    fn gen_set_int(&mut self, dst: IReg, value: i64) -> io::Result<()> {
        let mem = self.regs[&dst];
        let int = self.module[dst].ty.as_int();
        let size = self.int_rsize(int);

        self.out.mov(RAX + size, value)?;
        self.out.mov(mem, RAX + size)?;

        Ok(())
    }
    fn gen_sext(&mut self, dst: IReg, a: IReg) -> io::Result<()> {
        let to_ty = self.module[dst].ty.as_int();
        let from_ty = self.module[a].ty.as_int();
        let to_size = self.int_rsize(to_ty);
        let from_size = self.int_rsize(from_ty);
        let a_ptr = self.regs[&a];
        let dst_ptr = self.regs[&dst];

        let reg = RAX + to_size;

        self.out.movsx(reg, a_ptr + from_size)?;
        self.out.mov(dst_ptr, reg)?;

        Ok(())
    }
    fn gen_call(&mut self, dst: IReg, fun: FunID, args: ArgsID) -> io::Result<()> {
        let cc = self.module[fun].cc;
        match cc {
            CallConv::Simple => self.gen_call_simple_cc(dst, fun, args)?,
            CallConv::C => todo!(),
            CallConv::SysVEntry => todo!(),
        }
        Ok(())
    }
    fn gen_ret(&mut self, value: IReg) -> io::Result<()> {
        let fid = self.in_fun.unwrap();
        let cc = self.module[fid].cc;
        match cc {
            CallConv::Simple => self.gen_ret_simple_cc(value)?,
            CallConv::C => todo!(),
            CallConv::SysVEntry => todo!(),
        }

        Ok(())
    }
    fn gen_syscall_linux_x86_64(
        &mut self,
        dst: IReg,
        call_num: IReg,
        args: ArgsID,
    ) -> io::Result<()> {
        assert_eq!(self.os, Some(Os::Linux));
        let call_num_ptr = self.regs[&call_num];

        self.out.mov(RAX, call_num_ptr)?;

        let params = [RDI, RSI, RDX, R10, R8, R9];
        for (arg, param) in self.module[args].regs.iter().copied().zip(params) {
            let arg_ptr = self.regs[&arg];
            let arg_ty = self.module[arg].ty;
            let arg_layout = arg_ty.layout(self.module);
            let reg_size = self.layout_rsize(arg_layout);
            if reg_size != RSize::Quad {
                self.out.mov(param, 0)?;
            }
            let reg = param + reg_size;
            self.out.mov(reg, arg_ptr)?;
        }

        self.out.syscall()?;

        let dst_ptr = self.regs[&dst];
        let dst_ty = self.module[dst].ty;
        if dst_ty != Ty::Void {
            let dst_layout = dst_ty.layout(self.module);
            let reg = RAX + self.layout_rsize(dst_layout);
            self.out.mov(dst_ptr, reg)?;
        }

        Ok(())
    }

    fn get_block_label(&mut self, block: BlockID) -> String {
        if let Some(label) = self.blocks.get(&block) {
            label.clone()
        } else {
            let label = self.get_local_label();
            self.blocks.insert(block, label.clone());
            label
        }
    }
    fn get_local_label(&mut self) -> String {
        let id = self.local_counter;
        self.local_counter += 1;
        format!(".L{id}")
    }
    fn layout_rsize(&self, layout: Layout) -> RSize {
        match layout.size() {
            1 => RSize::Byte,
            2 => RSize::Word,
            4 => RSize::Double,
            8 => RSize::Quad,
            _ => unreachable!(),
        }
    }
    fn int_rsize(&self, int: ITy) -> RSize {
        match int {
            ITy::I8 => RSize::Byte,
            ITy::I16 => RSize::Word,
            ITy::I32 => RSize::Double,
            ITy::I64 => RSize::Quad,
        }
    }

    fn alloc(&mut self, size: u64) -> io::Result<()> {
        let size: i64 = size.try_into().unwrap();
        self.rsp -= size;
        self.out.add(RSP, -size)?;
        Ok(())
    }
    fn free(&mut self, size: u64) -> io::Result<()> {
        let size: i64 = size.try_into().unwrap();
        self.rsp = size;
        self.out.add(RSP, size)?;
        Ok(())
    }
    fn memcpy(&mut self, to: Mem, from: Mem, layout: Layout) -> io::Result<()> {
        if layout.size() == 0 {
            return Ok(());
        }

        let (reg, stride) = match layout.align() {
            1 => (AL, 1),
            2 => (AX, 2),
            4 => (EAX, 4),
            8.. => (RAX, 8),
            _ => unreachable!(),
        };

        for offset in (0..layout.size()).step_by(stride) {
            self.out.mov(reg, from + offset)?;
            self.out.mov(to + offset, reg)?;
        }

        Ok(())
    }
}
