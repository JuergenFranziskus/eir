use std::{
    collections::{HashMap, HashSet},
    io::{self, Write},
};

use crate::frontend::{instruction::Value, register::RegID as IReg};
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
    regs: HashMap<IReg, Mem<'a>>,
    vars: HashMap<VarID, Mem<'a>>,
    ptrs: HashMap<IReg, Mem<'a>>,
    rsp: i64,

    local_counter: u64,
    blocks: HashMap<BlockID, String>,

    in_fun: Option<FunID>,

    free_regs: HashSet<RName>,
    iregs_to_regs: HashMap<IReg, RName>,
    regs_to_iregs: HashMap<RName, IReg>,
    dirty_regs: HashSet<IReg>,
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
            ptrs: HashMap::new(),
            rsp: 0,

            local_counter: 0,
            blocks: HashMap::new(),

            in_fun: None,

            free_regs: HashSet::new(),
            iregs_to_regs: HashMap::new(),
            regs_to_iregs: HashMap::new(),
            dirty_regs: HashSet::new(),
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
                        GlobalInitializer::Value(_) => todo!(),
                        GlobalInitializer::String(string) => {
                            let bytes = string.as_bytes();
                            if bytes.is_empty() {
                                self.out.resb(0, Some(name))?
                            }
                            else {
                                self.out.db(string.as_bytes(), Some(name))?
                            }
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
            let name = &self.module[fid].name;
            self.out.ext_symbol(name)?;
            self.out.spacing()?;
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

        self.out.spacing()?;
        Ok(())
    }
    fn init_new_fun(&mut self) {
        self.regs.clear();
        self.vars.clear();
        self.ptrs.clear();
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
    fn collect_known_ptrs(&mut self) {
        let fid = self.in_fun.unwrap();
        for &block in &self.module[fid].blocks {
            for &instr in &self.module[block].instrs {
                if let Instr::SetVarPtr(dst, var) = instr {
                    let mem = self.vars[&var];
                    self.ptrs.insert(dst, mem);
                }
                else if let Instr::SetGlobalPtr(dst, global) = instr {
                    let mem = Mem::new() + &self.module[global].name;
                    self.ptrs.insert(dst, mem);
                }
            }
        }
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
        self.collect_known_ptrs();

        Ok(())
    }
    fn gen_call_simple_cc(&mut self, dst: IReg, fun: FunID, args: ArgsID) -> io::Result<()> {
        let (layout, offsets) = self.get_simple_cc_staging_layout(fun);

        self.alloc(layout.size())?;
        for (arg, offset) in self.module[args].regs.iter().copied().zip(offsets) {
            let to = RBP.mem() + self.rsp + offset;
            self.move_value_to_mem(to, arg)?;
        }

        let name = &self.module[fun].name;
        self.out.call(name)?;

        let from = RBP.mem() + self.rsp;
        self.move_mem_to_ireg(dst, from)?;

        self.free(layout.size())?;        

        Ok(())
    }
    fn gen_ret_simple_cc(&mut self, value: Value) -> io::Result<()> {
        let to = RBP.mem() + 16;
        self.move_value_to_mem(to, value)?;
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
        #[allow(unused_variables)]
        match instr {
            Instr::Set(dst, value) => self.gen_set(dst, value)?,
            Instr::SetVarPtr(dst, var_id) => self.gen_set_var_ptr(dst, var_id)?,
            Instr::SetGlobalPtr(dst, global_id) => self.set_global_ptr(dst, global_id)?,
            Instr::SetFunPtr(dst, fun_id) => todo!(),
            Instr::SetArray(dst, args) => todo!(),
            Instr::SetArraySplat(dst, value) => self.gen_set_array_splat(dst, value)?,
            Instr::SetRecord(dst, args) => self.gen_set_record(dst, args)?,
            Instr::SetPoison(dst) => todo!(),
            Instr::Binary(binary, dst, a, b) => self.gen_binary(binary, dst, a, b)?,
            Instr::Unary(unary, dst, a) => self.gen_unary(unary, dst, a)?,
            Instr::Select { dst, c, a, b } => self.gen_select(dst, c, a, b)?,
            Instr::Load { dst, ptr } => self.gen_load(dst, ptr)?,
            Instr::Store { ptr, value } => self.gen_store(ptr, value)?,
            Instr::Jump(tgt) => self.gen_jump(tgt)?,
            Instr::Branch(c, t, f) => self.gen_branch(c, t, f)?,
            Instr::Call { dst, fun, args } => self.gen_call(dst, fun, args)?,
            Instr::Ret(value) => self.gen_ret(value)?,
            Instr::IndexArray { dst, ptr, elem, index } => self.gen_index_array(dst, ptr, elem, index)?,
            Instr::IndexRecord { dst, ptr, rec, index } => todo!(),
            Instr::GetElement { dst, arr, index } => todo!(),
            Instr::SetElement { dst, arr, index, value } => todo!(),
            Instr::GetMember { dst, rec, index } => self.gen_get_member(dst, rec, index)?,
            Instr::SetMember { dst, rec, index, value } => todo!(),
            Instr::SyscallX64Linux(dst, call_num, args) => self.gen_syscall_linux_x64(dst, call_num, args)?,
        }
        Ok(())
    }

    fn gen_set(&mut self, dst: IReg, value: Value) -> io::Result<()> {
        self.move_value_to_ireg(dst, value)?;

        Ok(())
    }
    fn gen_set_var_ptr(&mut self, dst: IReg, var: VarID) -> io::Result<()> {
        let var_mem = self.vars[&var];
        self.out.lea(RBX, var_mem)?;
        self.move_reg_to_ireg(dst, RBX)?;
        Ok(())
    }
    fn set_global_ptr(&mut self, dst: IReg, global: GlobalID) -> io::Result<()> {
        let name = &self.module[global].name;
        self.out.lea(RBX, Mem::new() + name)?;
        self.move_reg_to_ireg(dst, RBX)?;
        Ok(())
    }
    fn gen_set_array_splat(&mut self, dst: IReg, value: Value) -> io::Result<()> {
        let Ty::Arr(arr) = self.module[dst].ty else { panic!() };
        let elem = self.module[arr].element;
        let size = self.module[arr].size;

        let elem_layout = elem.layout(self.module);
        let (_, stride) = elem_layout.repeated(size);

        let base = self.regs[&dst];

        if let Value::Int(val, ty) = value {

            let (rax, op) = match ty {
                ITy::I8 => (AL, Nasm::rep_stosb as fn(&mut Nasm<O>) -> io::Result<()>),
                ITy::I16 => (AX, Nasm::rep_stosw as fn(&mut Nasm<O>) -> io::Result<()>),
                ITy::I32 => (EAX, Nasm::rep_stosd as fn(&mut Nasm<O>) -> io::Result<()>),
                ITy::I64 => (RAX, Nasm::rep_stosq as fn(&mut Nasm<O>) -> io::Result<()>),
            };
            self.out.mov(rax, val)?;
            self.out.mov(RCX, size)?;
            self.out.lea(RDI, base)?;
            op(&mut self.out)?;
        }
        else {
            for i in 0..size {
                let offset = i * stride;
                let to = base + offset;
                self.move_value_to_mem(to, value)?;
            }
        }

        Ok(())
    }
    fn gen_set_record(&mut self, dst: IReg, args: ArgsID) -> io::Result<()> {
        let Ty::Rec(rec) = self.module[dst].ty else { panic!() };
        let (_, offsets) = self.rec_layout(rec);
        let args = &self.module[args].regs;
        let base = self.regs[&dst];
        
        for (&arg, offset) in args.into_iter().zip(offsets) {
            let to = base + offset;
            self.move_value_to_mem(to, arg)?;
        }

        Ok(())
    }
    fn gen_binary(&mut self, op: Binary, dst: IReg, a: Value, b: Value) -> io::Result<()> {
        match op {
            Binary::Add => self.gen_add(dst, a, b)?,
            Binary::Sub => self.gen_sub(dst, a, b)?,
            Binary::Mul => todo!(),
            Binary::IDiv => todo!(),
            Binary::UDiv => self.gen_udiv(dst, a, b)?,
            Binary::IMod => todo!(),
            Binary::UMod => self.gen_umod(dst, a, b)?,
            Binary::And => todo!(),
            Binary::Or => todo!(),
            Binary::Xor => todo!(),
            Binary::Shl => todo!(),
            Binary::Shr => todo!(),
            Binary::Sar => todo!(),
            Binary::Test(test) => self.gen_test(test, dst, a, b)?,
        }

        Ok(())
    }
    fn gen_add(&mut self, dst: IReg, a: Value, b: Value) -> io::Result<()> {
        let at = self.move_value_to_reg(RAX, a)?;
        let size = self.ty_rsize(at);

        if let Value::Int(bval, _) = b {
            self.out.add(RAX + size, bval)?;
        }
        else {
            self.move_value_to_reg(RDX, b)?;
            self.out.add(RAX + size, RDX + size)?;
        }
        self.move_reg_to_ireg(dst, RAX)?;

        Ok(())
    }
    fn gen_sub(&mut self, dst: IReg, a: Value, b: Value) -> io::Result<()> {
        let at = self.move_value_to_reg(RAX, a)?;
        let size = self.ty_rsize(at);

        if let Value::Int(bval, _) = b {
            self.out.sub(RAX + size, bval)?;
        }
        else {
            self.move_value_to_reg(RDX, b)?;
            self.out.sub(RAX + size, RDX + size)?;
        }
        self.move_reg_to_ireg(dst, RAX)?;

        Ok(())
    }
    fn gen_udiv(&mut self, dst: IReg, a: Value, b: Value) -> io::Result<()> {
        self.out.xor(EAX, EAX)?;
        let at = self.move_value_to_reg(RAX, a)?;
        self.move_value_to_reg(RCX, b)?;
        self.out.xor(EDX, EDX)?;
        let size = self.ty_rsize(at);
        self.out.div(RCX + size)?;
        self.move_reg_to_ireg(dst, RAX)?;
        Ok(())
    }
    fn gen_umod(&mut self, dst: IReg, a: Value, b: Value) -> io::Result<()> {
        self.out.xor(EAX, EAX)?;
        let at = self.move_value_to_reg(RAX, a)?;
        self.move_value_to_reg(RCX, b)?;
        self.out.xor(EDX, EDX)?;
        let size = self.ty_rsize(at);
        self.out.div(RCX + size)?;
        
        let Ty::Int(ty) = at else { panic!() };
        if ty == ITy::I8 {
            self.out.shr(AX, 8)?;
            self.move_reg_to_ireg(dst, AX)?;
        }
        else {
            self.move_reg_to_ireg(dst, RDX)?;
        }


        Ok(())
    }
    fn gen_test(&mut self, op: Test, dst: IReg, a: Value, b: Value) -> io::Result<()> {
        let cc = match op {
            Test::Equal => Cc::E,
            Test::NotEqual => Cc::Ne,
            Test::Above => Cc::A,
            Test::AboveEqual => Cc::Ae,
            Test::Below => Cc::B,
            Test::BelowEqual => Cc::Be,
            Test::Greater => Cc::G,
            Test::GreaterEqual => Cc::Ge,
            Test::Less => Cc::L,
            Test::LessEqual => Cc::Le,
        };

        let at = self.move_value_to_reg(RAX, a)?;
        self.move_value_to_reg(RDX, b)?;

        let size = self.ty_rsize(at);
        self.out.cmp(RAX + size, RDX + size)?;
        self.out.setcc(cc, AL)?;

        self.move_reg_to_ireg(dst, AL)?;

        Ok(())
    }
    fn gen_unary(&mut self, op: Unary, dst: IReg, a: Value) -> io::Result<()> {
        match op {
            Unary::Neg => self.gen_neg(dst, a)?,
            Unary::Not => todo!(),
            Unary::Sext => self.gen_sext(dst, a)?,
            Unary::Zext => todo!(),
            Unary::Trunc => self.gen_trunc(dst, a)?,
            Unary::IntToPtr => todo!(),
            Unary::PtrToInt => todo!(),
            Unary::Freeze => todo!(),
        }

        Ok(())
    }
    fn gen_neg(&mut self, dst: IReg, a: Value) -> io::Result<()> {
        let at = self.move_value_to_reg(RAX, a)?;
        let size = self.ty_rsize(at);
        self.out.neg(RAX + size)?;
        self.move_reg_to_ireg(dst, RAX)?;
        Ok(())
    }
    fn gen_sext(&mut self, dst: IReg, a: Value) -> io::Result<()> {
        let at = self.move_value_to_reg(RAX, a)?;
        let from_size = self.ty_rsize(at);
        let to_size = self.ty_rsize(self.module[dst].ty);
        self.out.movsx(RAX + to_size, RAX + from_size)?;
        self.move_reg_to_ireg(dst, RAX)?;
        Ok(())
    }
    fn gen_trunc(&mut self, dst: IReg, a: Value) -> io::Result<()> {
        self.move_value_to_reg(RAX, a)?;
        self.move_reg_to_ireg(dst, RAX)?;
        Ok(())
    }
    fn gen_select(&mut self, dst: IReg, c: Value, a: Value, b: Value) -> io::Result<()> {
        let at = self.module[dst].ty;

        self.move_value_to_reg(RCX, c)?;

        if self.ty_fits_reg(at) {
            let rsize = self.ty_rsize(at);
            self.move_value_to_reg(RAX, a)?;
            self.move_value_to_reg(RDX, b)?;
            self.out.cmp(CL, 0)?;

            self.out.cmov(Cc::E, RAX + rsize, RDX + rsize)?;
            self.move_reg_to_ireg(dst, RAX)?;
        }
        else {   
            let take_b = &self.get_local_label();
            let end = &self.get_local_label();
            
            self.out.jcc(Cc::E, take_b)?;
            
            self.move_value_to_ireg(dst, a)?;
            self.out.jmp(end)?;
            
            self.out.label(take_b)?;
            self.move_value_to_ireg(dst, b)?;
            

            self.out.label(end)?;
        }

        Ok(())
    }
    fn gen_load(&mut self, dst: IReg, ptr: IReg) -> io::Result<()> {
        if let Some(&mem) = self.ptrs.get(&ptr) {
            self.move_mem_to_ireg(dst, mem)?;
            
        }
        else {   
            self.move_ireg_to_reg(RBX, ptr)?;
            self.move_mem_to_ireg(dst, RBX.mem())?;
        }

        Ok(())
    }
    fn gen_store(&mut self, ptr: IReg, value: Value) -> io::Result<()> {
        if let Some(&mem) = self.ptrs.get(&ptr) {
            self.move_value_to_mem(mem, value)?;
        }
        else {   
            self.move_ireg_to_reg(RBX, ptr)?;
            self.move_value_to_mem(RBX.mem(), value)?;
        }

        Ok(())
    }
    fn gen_jump(&mut self, tgt: JumpTarget) -> io::Result<()> {
        self.perform_jump(tgt)?;

        Ok(())
    }
    fn gen_branch(&mut self, c: Value, t: JumpTarget, f: JumpTarget) -> io::Result<()> {
        self.move_value_to_reg(AL, c)?;
        self.out.cmp(AL, 0)?;

        let targs = !self.module[t.args].regs.is_empty();
        let fargs = !self.module[f.args].regs.is_empty();

        match (targs, fargs) {
            (false, false) => {
                let then_label = &self.get_block_label(t.block);
                let else_label = &self.get_block_label(f.block);

                self.out.jcc(Cc::Ne, then_label)?;
                self.out.jmp(else_label)?;
            }
            (false, true) => {
                let then_label = &self.get_block_label(t.block);

                self.out.jcc(Cc::Ne, then_label)?;
                self.perform_jump(f)?;
            }
            (true, false) => {
                let else_label = &self.get_block_label(f.block);

                self.out.jcc(Cc::E, else_label)?;
                self.perform_jump(t)?;
            }
            (true, true) => {
                let else_branch = &self.get_local_label();
                
                self.out.jcc(Cc::E, else_branch)?;
                self.perform_jump(t)?;

                self.out.label(else_branch)?;
                self.perform_jump(f)?;
            }
        }

        Ok(())
    }
    fn gen_call(&mut self, dst: IReg, fid: FunID, args: ArgsID) -> io::Result<()> {
        match self.module[fid].cc {
            CallConv::Simple => self.gen_call_simple_cc(dst, fid, args)?,
            CallConv::C => todo!(),
            CallConv::SysVEntry => todo!(),
        }

        Ok(())
    }
    fn gen_ret(&mut self, value: Value) -> io::Result<()> {
        let fun = self.in_fun.unwrap();
        match self.module[fun].cc {
            CallConv::Simple => self.gen_ret_simple_cc(value)?,
            CallConv::C => todo!(),
            CallConv::SysVEntry => todo!(),
        }

        Ok(())
    }
    fn gen_index_array(&mut self, dst: IReg, ptr: IReg, elem: Ty, index: Value) -> io::Result<()> {
        self.move_ireg_to_reg(RBX, ptr)?;
        self.move_value_to_reg(RAX, index)?;

        let layout = elem.layout(self.module);
        let size = layout.size();
        match size {
            0 => self.out.xor(EAX, EAX)?,
            1 => (),
            or if or.is_power_of_two() => {
                let log = or.checked_ilog2().unwrap();
                self.out.shl(RAX, log)?;
            }
            or => {
                self.out.imul2(RAX, or)?;
            }
        }

        self.out.add(RBX, RAX)?;
        self.move_reg_to_ireg(dst, RBX)?;

        Ok(())
    }
    fn gen_get_member(&mut self, dst: IReg, rec: IReg, index: u64) -> io::Result<()> {
        let Ty::Rec(rty) = self.module[rec].ty else { panic!() };
        let (_, offsets) = self.rec_layout(rty);
        let offset = offsets[index as usize];
        let base = self.regs[&rec];

        let from = base + offset;
        self.move_mem_to_ireg(dst, from)?;

        Ok(())
    }
    fn gen_syscall_linux_x64(&mut self, dst: IReg, call_num: Value, args: ArgsID) -> io::Result<()> {
        assert_eq!(self.os, Some(Os::Linux));

        let regs = [RDI, RSI, RDX, R10, R8, R9];
        let args = &self.module[args].regs;

        for (&arg, reg) in args.into_iter().zip(regs) {
            self.out.xor(reg + RSize::Double, reg + RSize::Double)?;
            self.move_value_to_reg(reg, arg)?;
        }

        self.out.xor(EAX, EAX)?;
        self.move_value_to_reg(RAX, call_num)?;
        self.out.syscall()?;

        self.move_reg_to_ireg(dst, RAX)?;

        Ok(())
    }


    fn perform_jump(&mut self, tgt: JumpTarget) -> io::Result<()> {
        let name = &self.get_block_label(tgt.block);

        let args = &self.module[tgt.args].regs;
        let params = &self.module[tgt.block].params;
        for (&param, &arg) in params.into_iter().zip(args) {
            self.move_value_to_ireg(param, arg)?;
        }

        self.out.jmp(name)?;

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
    fn ty_fits_reg(&self, ty: Ty) -> bool {
        match ty {
            Ty::Void => true,
            Ty::Bool => true,
            Ty::Int(_) => true,
            Ty::Ptr => true,
            Ty::Arr(_) => false,
            Ty::Rec(_) => false,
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

        let needed_steps = layout.size() / layout.align().min(8);

        if needed_steps > 2 {
            self.out.lea(RDI, to)?;
            self.out.lea(RSI, from)?;
            let (divisor, op) = match layout.align() {
                1 =>   (1, Nasm::rep_movsb as fn(&mut Nasm<O>) -> io::Result<()>),
                2 =>   (2, Nasm::rep_movsw as fn(&mut Nasm<O>) -> io::Result<()>),
                4 =>   (4, Nasm::rep_movsd as fn(&mut Nasm<O>) -> io::Result<()>),
                8.. => (8, Nasm::rep_movsq as fn(&mut Nasm<O>) -> io::Result<()>),
                _ => unreachable!(),
            };
            let count = layout.size() / divisor;
            self.out.mov(RCX, count)?;
            op(&mut self.out)?;
        }
        else {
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
        }

        Ok(())
    }
    fn move_mem_to_ireg(&mut self, to: IReg, from: Mem) -> io::Result<Ty> {
        if self.module[to].ty == Ty::Void { return Ok(Ty::Void); }
        let ty = self.module[to].ty;
        let to = self.regs[&to];
        let layout = ty.layout(self.module);
        self.memcpy(to, from, layout)?;
        Ok(ty)
    }
    fn move_ireg_to_mem(&mut self, to: Mem, reg: IReg) -> io::Result<Ty> {
        let ty = self.module[reg].ty;
        if ty == Ty::Void { return Ok(Ty::Void); }


        let from = self.regs[&reg];
        let layout = ty.layout(self.module);
        self.memcpy(to, from, layout)?;
        Ok(ty)
    }
    fn move_ireg_to_reg(&mut self, to: Reg, from: IReg) -> io::Result<Ty> {
        if self.module[from].ty == Ty::Void { return Ok(Ty::Void); }

        let ty = self.module[from].ty;
        let rsize = self.ty_rsize(ty);

        
        let to = to + rsize;
        let from_mem = self.regs[&from];
        
        self.out.mov(to, from_mem)?;

        Ok(ty)
    }
    fn move_reg_to_ireg(&mut self, to: IReg, from: Reg) -> io::Result<Ty> {
        if self.module[to].ty == Ty::Void { return Ok(Ty::Void); }

        let ty = self.module[to].ty;
        let rsize = self.ty_rsize(ty);
        let from = from + rsize;
        let to_mem = self.regs[&to];
        
        self.out.mov(to_mem, from)?;

        Ok(ty)
    }
    fn move_value_to_mem(&mut self, to: Mem, from: Value) -> io::Result<Ty> {
        let ty = match from {
            Value::Void => Ty::Void,
            Value::Reg(reg_id) => self.move_ireg_to_mem(to, reg_id)?,
            Value::Bool(value) => { self.out.mov(to + RSize::Byte, value as u8)?; Ty::Bool},
            Value::Int(value, ity) => {
                let rsize = self.int_rsize(ity);
                self.out.mov(to + rsize, value)?;
                ity.into()
            }
        };

        Ok(ty)
    }
    fn move_value_to_ireg(&mut self, to: IReg, from: Value) -> io::Result<Ty> {
        let to_mem = self.regs[&to];
        self.move_value_to_mem(to_mem, from)
    }
    fn move_value_to_reg(&mut self, to: Reg, from: Value) -> io::Result<Ty> {
        
        let ty = match from {
            Value::Void => Ty::Void,
            Value::Reg(reg_id) => self.move_ireg_to_reg(to, reg_id)?,
            Value::Bool(value) => { self.out.mov(to + RSize::Double, value as u32)?; Ty::Bool },
            Value::Int(value, ity) => {
                let rsize = self.int_rsize(ity);
                self.out.mov(to + rsize, value)?;
                ity.into()
            }
        };

        Ok(ty)
    }

}
