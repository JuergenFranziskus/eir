use std::{
    collections::HashMap,
    io::{self, Write},
};

use crate::frontend::register::RegID as IReg;
use crate::{
    backends::x86_64::writer::nasm::Cc,
    frontend::{
        global::{GlobalID, GlobalInitializer, GlobalMode},
        instruction::{Binary, JumpTarget, Test, Unary},
        types::RecTyID,
    },
};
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
        self.out.spacing()?;

        self.out.bss()?;
        self.gen_globals(false)?;
        self.out.spacing()?;

        self.out.data()?;
        self.gen_globals(true)?;
        self.out.spacing()?;

        self.out.text()?;
        for fid in self.module.funs() {
            self.gen_fun(fid)?;
            self.out.spacing()?;
        }

        Ok(())
    }
    fn gen_globals(&mut self, do_inits: bool) -> io::Result<()> {
        for gid in self.module.globals() {
            self.gen_global(gid, do_inits)?;
        }
        Ok(())
    }
    fn gen_global(&mut self, gid: GlobalID, do_inits: bool) -> io::Result<()> {
        let global = &self.module[gid];
        let layout = global.ty.layout(self.module);

        match &global.mode {
            GlobalMode::Extern => (),
            GlobalMode::Define { export, init } => {
                if init.is_some() != do_inits {
                    return Ok(());
                }

                let name = &global.name;
                if *export {
                    self.out.global(name)?;
                }

                if let Some(init) = init {
                    match init {
                        GlobalInitializer::Bool(_) => todo!(),
                        GlobalInitializer::Int(_) => todo!(),
                        GlobalInitializer::String(string) => {
                            self.out.db(string.as_bytes(), Some(name))?
                        }
                    }
                } else {
                    self.out.resb(layout.size(), Some(name))?;
                }
            }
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
        self.out.spacing()?;

        for block in sort_set(&self.module[fid].blocks, |b| b.0) {
            self.gen_block(block)?;
            self.out.spacing()?;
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
        let params = &self.module[fid].params;
        // dbg!(params);
        for &param in params {
            let p_layout = self.module[param].ty.layout(self.module);
            let offset = layout.extend(p_layout);
            offsets.push(offset.try_into().unwrap());
            //dbg!(p_layout, layout);
        }

        layout.pad_to_align();
        // dbg!(layout);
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
        self.out.comment(&format!("{instr:?}"))?;

        match instr {
            Instr::SetVoid(_dst) => (),
            Instr::SetBool(dst, value) => self.gen_set_bool(dst, value)?,
            Instr::SetInt(dst, value) => self.gen_set_int(dst, value)?,
            Instr::SetVarPtr(dst, var) => self.gen_set_var_ptr(dst, var)?,
            Instr::SetGlobalPtr(dst, global) => self.gen_set_global_ptr(dst, global)?,
            Instr::SetArraySplat(dst, value, size) => self.gen_set_arr_splat(dst, value, size)?,
            Instr::SetRecord(dst, args) => self.gen_set_record(dst, args)?,
            Instr::Binary(Binary::Add, dst, a, b) => self.gen_add(dst, a, b)?,
            Instr::Binary(Binary::Sub, dst, a, b) => self.gen_sub(dst, a, b)?,
            Instr::Binary(Binary::Mul, dst, a, b) => self.gen_mul(dst, a, b)?,
            Instr::Binary(Binary::UDiv, dst, a, b) => self.gen_udiv(dst, a, b)?,
            Instr::Binary(Binary::IDiv, dst, a, b) => self.gen_idiv(dst, a, b)?,
            Instr::Binary(Binary::UMod, dst, a, b) => self.gen_umod(dst, a, b)?,
            Instr::Binary(Binary::IMod, dst, a, b) => self.gen_imod(dst, a, b)?,
            Instr::Binary(Binary::Test(Test::Equal), dst, a, b) => {
                self.gen_test_eq(dst, a, b, false)?
            }
            Instr::Binary(Binary::Test(Test::NotEqual), dst, a, b) => {
                self.gen_test_eq(dst, a, b, true)?
            }
            Instr::Binary(Binary::Test(Test::Less), dst, a, b) => {
                self.gen_test(dst, a, b, Cc::L)?
            }
            Instr::Binary(Binary::Test(Test::LessEqual), dst, a, b) => {
                self.gen_test(dst, a, b, Cc::Le)?
            }
            Instr::Binary(Binary::Test(Test::Greater), dst, a, b) => {
                self.gen_test(dst, a, b, Cc::G)?
            }
            Instr::Binary(Binary::Test(Test::GreaterEqual), dst, a, b) => {
                self.gen_test(dst, a, b, Cc::Ge)?
            }
            Instr::Binary(Binary::Test(Test::Above), dst, a, b) => {
                self.gen_test(dst, a, b, Cc::A)?
            }
            Instr::Binary(Binary::Test(Test::AboveEqual), dst, a, b) => {
                self.gen_test(dst, a, b, Cc::Ae)?
            }
            Instr::Binary(Binary::Test(Test::Below), dst, a, b) => {
                self.gen_test(dst, a, b, Cc::B)?
            }
            Instr::Binary(Binary::Test(Test::BelowEqual), dst, a, b) => {
                self.gen_test(dst, a, b, Cc::Be)?
            }
            Instr::Unary(Unary::Neg, dst, a) => self.gen_neg(dst, a)?,
            Instr::Unary(Unary::Sext, dst, a) => self.gen_sext(dst, a)?,
            Instr::Unary(Unary::Zext, dst, a) => self.gen_zext(dst, a)?,
            Instr::Unary(Unary::Trunc, dst, a) => self.gen_trunc(dst, a)?,
            Instr::Select { dst, c, a, b } => self.gen_select(dst, c, a, b)?,
            Instr::Load { dst, ptr } => self.gen_load(dst, ptr)?,
            Instr::Store { ptr, value } => self.gen_store(ptr, value)?,
            Instr::Jump(tgt) => self.gen_jump(tgt)?,
            Instr::Branch(c, t, f) => self.gen_branch(c, t, f)?,
            Instr::Call { dst, fun, args } => self.gen_call(dst, fun, args)?,
            Instr::Ret(value) => self.gen_ret(value)?,
            Instr::IndexArray {
                dst,
                ptr,
                elem,
                index,
            } => self.gen_index_array(dst, ptr, elem, index)?,
            Instr::GetMember { dst, rec, index } => self.gen_get_member(dst, rec, index)?,
            Instr::SyscallX64Linux(dst, call_num, args) => {
                self.gen_syscall_linux_x86_64(dst, call_num, args)?
            }
            or => todo!("cannot yet compile {or:?}"),
        }
        Ok(())
    }

    fn gen_set_bool(&mut self, dst: IReg, value: bool) -> io::Result<()> {
        let value = if value { 1 } else { 0 };
        let mem = self.regs[&dst];
        self.out.mov(mem + RSize::Byte, value)?;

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
    fn gen_set_var_ptr(&mut self, dst: IReg, var: VarID) -> io::Result<()> {
        let slot = self.vars[&var];
        self.out.lea(RAX, slot)?;
        let to = self.regs[&dst];
        self.out.mov(to, RAX)?;
        Ok(())
    }
    fn gen_set_global_ptr(&mut self, dst: IReg, global: GlobalID) -> io::Result<()> {
        let name = &self.module[global].name;
        self.out.lea(RBX, Mem::new() + name)?;
        let dst_mem = self.regs[&dst];
        self.out.mov(dst_mem, RBX)?;

        Ok(())
    }
    fn gen_set_arr_splat(&mut self, dst: IReg, value: IReg, size: u64) -> io::Result<()> {
        let from = self.regs[&value];
        let to = self.regs[&dst];
        let layout = self.module[value].ty.layout(self.module);
        let stride = layout.size();

        for i in 0..size {
            let offset = i * stride;
            self.memcpy(to + offset, from, layout)?;
        }

        Ok(())
    }
    fn gen_set_record(&mut self, dst: IReg, args: ArgsID) -> io::Result<()> {
        let Ty::Rec(ty) = self.module[dst].ty else {
            panic!()
        };
        let (_layout, offsets) = self.rec_layout(ty);

        let dst_mem = self.regs[&dst];

        for (&arg, offset) in self.module[args].regs.iter().zip(offsets) {
            let arg_ty = self.module[arg].ty;
            let arg_layout = arg_ty.layout(self.module);
            let arg_mem = self.regs[&arg];
            self.memcpy(dst_mem + offset, arg_mem, arg_layout)?;
        }

        Ok(())
    }

    fn gen_add(&mut self, dst: IReg, a: IReg, b: IReg) -> io::Result<()> {
        let ty = self.module[a].ty.as_int();
        let size = self.int_rsize(ty);
        let rax = RAX + size;
        let rdx = RDX + size;

        let ap = self.regs[&a];
        let bp = self.regs[&b];
        let dp = self.regs[&dst];

        self.out.mov(rax, ap)?;
        self.out.mov(rdx, bp)?;
        self.out.add(rax, rdx)?;
        self.out.mov(dp, rax)?;

        Ok(())
    }
    fn gen_sub(&mut self, dst: IReg, a: IReg, b: IReg) -> io::Result<()> {
        let ty = self.module[a].ty.as_int();
        let size = self.int_rsize(ty);
        let rax = RAX + size;
        let rdx = RDX + size;

        let ap = self.regs[&a];
        let bp = self.regs[&b];
        let dp = self.regs[&dst];

        self.out.mov(rax, ap)?;
        self.out.mov(rdx, bp)?;
        self.out.sub(rax, rdx)?;
        self.out.mov(dp, rax)?;

        Ok(())
    }
    fn gen_mul(&mut self, dst: IReg, a: IReg, b: IReg) -> io::Result<()> {
        let ty = self.module[a].ty.as_int();
        let size = self.int_rsize(ty);
        let rax = RAX + size;
        let rdx = RDX + size;

        let ap = self.regs[&a];
        let bp = self.regs[&b];
        let dp = self.regs[&dst];

        self.out.mov(rax, ap)?;
        self.out.mov(rdx, bp)?;
        self.out.imul2(rax, rdx)?;
        self.out.mov(dp, rax)?;

        Ok(())
    }
    fn gen_udiv(&mut self, dst: IReg, a: IReg, b: IReg) -> io::Result<()> {
        let ty = self.module[a].ty.as_int();
        let size = self.int_rsize(ty);
        let rax = RAX + size;
        let rcx = RCX + size;

        let ap = self.regs[&a];
        let bp = self.regs[&b];
        let dp = self.regs[&dst];

        self.out.xor(EAX, EAX)?;
        self.out.xor(EDX, EDX)?;
        self.out.mov(rax, ap)?;
        self.out.mov(rcx, bp)?;
        self.out.div(rcx)?;
        self.out.mov(dp, rax)?;

        Ok(())
    }
    fn gen_idiv(&mut self, dst: IReg, a: IReg, b: IReg) -> io::Result<()> {
        let ty = self.module[a].ty.as_int();
        let size = self.int_rsize(ty);
        let rax = RAX + size;
        let rcx = RCX + size;

        let ap = self.regs[&a];
        let bp = self.regs[&b];
        let dp = self.regs[&dst];

        self.out.xor(EAX, EAX)?;
        self.out.mov(rax, ap)?;

        match ty {
            ITy::I8 => self.out.movsx(AX, AL)?,
            ITy::I16 => self.out.cwd()?,
            ITy::I32 => self.out.cdq()?,
            ITy::I64 => self.out.cqo()?,
        }

        self.out.mov(rcx, bp)?;
        self.out.div(rcx + size)?;
        self.out.mov(dp, rax)?;

        Ok(())
    }
    fn gen_umod(&mut self, dst: IReg, a: IReg, b: IReg) -> io::Result<()> {
        let ty = self.module[a].ty.as_int();
        let size = self.int_rsize(ty);
        let rax = RAX + size;
        let rdx = RDX + size;
        let rcx = RCX + size;

        let ap = self.regs[&a];
        let bp = self.regs[&b];
        let dp = self.regs[&dst];

        self.out.xor(EAX, EAX)?;
        self.out.xor(EDX, EDX)?;
        self.out.mov(rax, ap)?;
        self.out.mov(rcx, bp)?;
        self.out.div(rcx)?;

        if ty == ITy::I8 {
            self.out.shr(AX, 8)?;
            self.out.mov(dp, AL)?;
        } else {
            self.out.mov(dp, rdx)?;
        }

        Ok(())
    }
    fn gen_imod(&mut self, dst: IReg, a: IReg, b: IReg) -> io::Result<()> {
        let ty = self.module[a].ty.as_int();
        let size = self.int_rsize(ty);
        let rax = RAX + size;
        let rdx = RDX + size;
        let rcx = RCX + size;

        let ap = self.regs[&a];
        let bp = self.regs[&b];
        let dp = self.regs[&dst];

        self.out.xor(EAX, EAX)?;
        self.out.mov(rax, ap)?;

        match ty {
            ITy::I8 => self.out.movsx(AX, AL)?,
            ITy::I16 => self.out.cwd()?,
            ITy::I32 => self.out.cdq()?,
            ITy::I64 => self.out.cqo()?,
        }

        self.out.mov(rcx, bp)?;
        self.out.div(rcx + size)?;

        if ty == ITy::I8 {
            self.out.shr(AX, 8)?;
            self.out.mov(dp, AL)?;
        } else {
            self.out.mov(dp, rdx)?;
        }

        Ok(())
    }
    fn gen_test_eq(&mut self, dst: IReg, a: IReg, b: IReg, ne: bool) -> io::Result<()> {
        let ty = self.module[a].ty;
        let size = self.ty_rsize(ty);
        let rax = RAX + size;

        let cc = if ne { Cc::Ne } else { Cc::E };

        let a_mem = self.regs[&a];
        let b_mem = self.regs[&b];
        let dst_mem = self.regs[&dst];
        self.out.mov(rax, a_mem)?;
        self.out.cmp(rax, b_mem)?;
        self.out.setcc(cc, CL)?;
        self.out.mov(dst_mem, CL)?;

        Ok(())
    }
    fn gen_test(&mut self, dst: IReg, a: IReg, b: IReg, cc: Cc) -> io::Result<()> {
        let ty = self.module[a].ty;
        let size = self.ty_rsize(ty);
        let rax = RAX + size;

        let a_mem = self.regs[&a];
        let b_mem = self.regs[&b];
        let dst_mem = self.regs[&dst];

        self.out.mov(rax, a_mem)?;
        self.out.cmp(rax, b_mem)?;
        self.out.setcc(cc, CL)?;
        self.out.mov(dst_mem, CL)?;

        Ok(())
    }
    fn gen_neg(&mut self, dst: IReg, a: IReg) -> io::Result<()> {
        let ty = self.module[a].ty.as_int();
        let size = self.int_rsize(ty);
        let rax = RAX + size;

        let a_mem = self.regs[&a];
        let dst_mem = self.regs[&dst];

        self.out.mov(rax, a_mem)?;
        self.out.neg(rax)?;
        self.out.mov(dst_mem, rax)?;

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
    fn gen_zext(&mut self, dst: IReg, a: IReg) -> io::Result<()> {
        let to_ty = self.module[dst].ty.as_int();
        let from_ty = self.module[a].ty.as_int();
        let to_size = self.int_rsize(to_ty);
        let from_size = self.int_rsize(from_ty);
        let a_ptr = self.regs[&a];
        let dst_ptr = self.regs[&dst];

        let reg = RAX + to_size;

        self.out.movzx(reg, a_ptr + from_size)?;
        self.out.mov(dst_ptr, reg)?;

        Ok(())
    }
    fn gen_trunc(&mut self, dst: IReg, a: IReg) -> io::Result<()> {
        let to_ty = self.module[dst].ty.as_int();
        let from_ty = self.module[a].ty.as_int();
        let to_size = self.int_rsize(to_ty);
        let from_size = self.int_rsize(from_ty);
        let a_ptr = self.regs[&a];
        let dst_ptr = self.regs[&dst];

        let reg = RAX + to_size;

        self.out.mov(reg + from_size, a_ptr)?;
        self.out.mov(dst_ptr, reg)?;

        Ok(())
    }

    fn gen_select(&mut self, dst: IReg, c: IReg, a: IReg, b: IReg) -> io::Result<()> {
        let dst_mem = self.regs[&dst];
        let c_mem = self.regs[&c];
        let a_mem = self.regs[&a];
        let b_mem = self.regs[&b];

        let ty = self.module[a].ty;
        let size = self.ty_rsize(ty);
        let rax = RAX + size;

        self.out.mov(rax, a_mem)?;
        self.out.mov(CL, c_mem)?;
        self.out.cmp(CL, 0)?;
        self.out.cmov(Cc::E, rax, b_mem)?;
        self.out.mov(dst_mem, rax)?;

        Ok(())
    }

    fn gen_load(&mut self, dst: IReg, ptr: IReg) -> io::Result<()> {
        let dst_mem = self.regs[&dst];
        let ty = self.module[dst].ty;
        let layout = ty.layout(self.module);

        let ptr_mem = self.regs[&ptr];
        self.out.mov(RBX, ptr_mem)?;
        self.memcpy(dst_mem, RBX.mem(), layout)?;

        Ok(())
    }
    fn gen_store(&mut self, ptr: IReg, value: IReg) -> io::Result<()> {
        let ptr_mem = self.regs[&ptr];
        self.out.mov(RBX, ptr_mem)?;
        let value_mem = self.regs[&value];
        let layout = self.module[value].ty.layout(self.module);
        self.memcpy(RBX.mem(), value_mem, layout)?;

        Ok(())
    }

    fn gen_jump(&mut self, tgt: JumpTarget) -> io::Result<()> {
        self.perform_jump(tgt)?;
        Ok(())
    }
    fn gen_branch(&mut self, c: IReg, t: JumpTarget, f: JumpTarget) -> io::Result<()> {
        let c_mem = self.regs[&c];
        self.out.mov(AL, c_mem)?;
        self.out.cmp(AL, 0)?;

        let ta = !self.module[t.args].regs.is_empty();
        let fa = !self.module[f.args].regs.is_empty();

        match (ta, fa) {
            (true, true) => {
                let take_false = self.get_local_label();

                self.out.jcc(Cc::E, &take_false)?;
                self.perform_jump(t)?;

                self.out.label(&take_false)?;
                self.perform_jump(f)?;
            }
            (true, false) => {
                let false_label = self.get_block_label(f.block);
                self.out.jcc(Cc::E, &false_label)?;
                self.perform_jump(t)?;
            }
            (false, true) => {
                let true_label = self.get_block_label(t.block);
                self.out.jcc(Cc::Ne, &true_label)?;
                self.perform_jump(f)?;
            }
            (false, false) => {
                let false_label = self.get_block_label(f.block);
                let true_label = self.get_block_label(t.block);
                self.out.jcc(Cc::E, &false_label)?;
                self.out.jmp(&true_label)?;
            }
        }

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

    fn gen_index_array(&mut self, dst: IReg, ptr: IReg, elem: Ty, index: IReg) -> io::Result<()> {
        let index_mem = self.regs[&index];
        self.out.mov(RBX, index_mem)?;
        let layout = elem.layout(self.module);
        let size = layout.size();
        if size == 0 {
            self.out.xor(EBX, EBX)?;
        } else if size == 1 {
            ()
        } else if size.is_power_of_two() {
            let shift = size.checked_ilog2().unwrap();
            self.out.shl(RBX, shift)?;
        } else {
            self.out.imul2(RBX, size)?;
        }

        let base_mem = self.regs[&ptr];
        self.out.add(RBX, base_mem)?;

        let dst_mem = self.regs[&dst];
        self.out.mov(dst_mem, RBX)?;

        Ok(())
    }
    fn gen_get_member(&mut self, dst: IReg, rec: IReg, index: u64) -> io::Result<()> {
        let Ty::Rec(ty) = self.module[rec].ty else {
            panic!()
        };
        let (_, offsets) = self.rec_layout(ty);
        let index = index as usize;
        let offset = offsets[index];
        let ty = self.module[ty].members[index];
        let layout = ty.layout(self.module);
        let dst_mem = self.regs[&dst];
        let rec_mem = self.regs[&rec] + offset;

        self.memcpy(dst_mem, rec_mem, layout)?;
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
                let e = param + RSize::Double;
                self.out.xor(e, e)?;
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

    fn perform_jump(&mut self, tgt: JumpTarget) -> io::Result<()> {
        let block = tgt.block;
        let args = tgt.args;

        let params = &self.module[block].params;
        let args = &self.module[args].regs;

        for (&p, &a) in params.iter().zip(args) {
            let a_mem = self.regs[&a];
            let p_mem = self.regs[&p];
            let layout = self.module[a].ty.layout(self.module);
            self.memcpy(p_mem, a_mem, layout)?;
        }

        let name = self.get_block_label(block);
        self.out.jmp(&name)?;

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
    fn ty_rsize(&self, ty: Ty) -> RSize {
        match ty {
            Ty::Void => RSize::Byte,
            Ty::Bool => RSize::Byte,
            Ty::Int(ity) => self.int_rsize(ity),
            Ty::Ptr => RSize::Quad,
            Ty::Arr(_arr_ty_id) => todo!(),
            Ty::Rec(_rec_ty_id) => todo!(),
        }
    }
    fn rec_layout(&self, ty: RecTyID) -> (Layout, Vec<u64>) {
        let mut layout = Layout::new(0, 1);
        let mut offsets = Vec::new();
        for &member in &self.module[ty].members {
            let member_layout = member.layout(self.module);
            let offset = layout.extend(member_layout);
            offsets.push(offset);
        }

        layout.pad_to_align();

        (layout, offsets)
    }

    fn alloc(&mut self, size: u64) -> io::Result<()> {
        if size == 0 {
            return Ok(());
        };
        let size: i64 = size.try_into().unwrap();
        self.rsp -= size;
        self.out.add(RSP, -size)?;
        self.out.comment(&format!("ALLOCA rsp = {}", self.rsp))?;
        Ok(())
    }
    fn free(&mut self, size: u64) -> io::Result<()> {
        if size == 0 {
            return Ok(());
        };
        let size: i64 = size.try_into().unwrap();
        self.rsp += size;
        self.out.add(RSP, size)?;
        self.out.comment(&format!("FREEA rsp = {}", self.rsp))?;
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
