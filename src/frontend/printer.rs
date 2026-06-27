use std::{
    collections::HashMap,
    io::{self, Write},
};

use crate::{
    frontend::{
        block::BlockID,
        function::FunID,
        global::{GlobalID, GlobalInitializer, GlobalMode},
        instruction::{ArgsID, Binary, Instr, JumpTarget, Test, Unary, Value},
        module::Module,
        register::{RegID, VarID},
        types::{ITy, RecTyID, Ty},
    },
    util::sort_set,
};

pub struct Printer<'a, O> {
    o: O,
    module: &'a Module,
    regs: HashMap<RegID, u64>,
    blocks: HashMap<BlockID, u64>,
    vars: HashMap<VarID, u64>,
}
impl<'a, O: Write> Printer<'a, O> {
    pub fn new(o: O, module: &'a Module) -> Self {
        Self {
            o,
            module,
            regs: HashMap::new(),
            blocks: HashMap::new(),
            vars: HashMap::new(),
        }
    }

    pub fn print(&mut self) -> io::Result<()> {
        for rec_ty in self.module.rec_tys() {
            self.print_rec_ty(rec_ty)?;
        }
        writeln!(self.o)?;
        writeln!(self.o)?;
        for global in self.module.globals() {
            self.print_global(global)?;
        }

        writeln!(self.o)?;
        writeln!(self.o)?;

        for fun in self.module.funs() {
            self.print_fun(fun)?;
            writeln!(self.o)?;
        }

        Ok(())
    }

    fn print_rec_ty(&mut self, rec: RecTyID) -> io::Result<()> {
        self.print_rec_ty_id(rec)?;
        write!(self.o, " = record ")?;
        let ty = &self.module[rec];
        self.print_tys("{ ", &ty.members, " }")?;

        Ok(())
    }

    fn print_global(&mut self, gid: GlobalID) -> io::Result<()> {
        self.print_global_id(gid)?;

        let name = &self.module[gid].name;
        write!(self.o, ": {name} ")?;       
        self.print_ty(self.module[gid].ty)?;
        write!(self.o, " = ")?;

         match &self.module[gid].mode {
            GlobalMode::Extern => write!(self.o, "extern")?,
            GlobalMode::Define { export, init } => {
                if *export {
                    write!(self.o, "export")?;
                }

                if let Some(init) = init {
                    if *export {
                        write!(self.o, " ")?;
                    }

                    self.print_global_initializer(init)?;
                }
            },
        }
        
        writeln!(self.o, ";")?;

        Ok(())
    }
    fn print_global_initializer(&mut self, init: &GlobalInitializer) -> io::Result<()> {
        match init {
            GlobalInitializer::Value(value) => self.print_value(*value)?,
            GlobalInitializer::String(src) => {
                write!(self.o, "\"")?;
                for c in src.escape_default() {
                    write!(self.o, "{c}")?;
                }
                write!(self.o, "\"")?;
            }
        }
        
        Ok(())
    }

    fn print_fun(&mut self, fid: FunID) -> io::Result<()> {
        self.regs.clear();
        self.blocks.clear();
        self.vars.clear();

        let fun = &self.module[fid];

        write!(self.o, "fun {} ", fun.name)?;
        self.print_ty(fun.ret)?;
        self.print_regs(" ( ", &fun.params, " )")?;
        writeln!(self.o, ":")?;

        let vars = sort_set(&self.module[fid].vars, |v| v.0);
        let has_vars = !vars.is_empty();
        for var in vars {
            self.print_var(var)?;
        }
        if has_vars {
            writeln!(self.o)?;
        }

        let blocks = sort_set(&self.module[fid].blocks, |b| b.0);
        for block in blocks {
            self.print_block(block)?;
            writeln!(self.o)?;
        }

        Ok(())
    }
    fn print_var(&mut self, var: VarID) -> io::Result<()> {
        let ty = self.module[var].ty;
        write!(self.o, "  ")?;
        self.print_var_id(var)?;
        write!(self.o, " ")?;
        self.print_ty(ty)?;
        writeln!(self.o)?;

        Ok(())
    }
    fn print_block(&mut self, bid: BlockID) -> io::Result<()> {
        let block = &self.module[bid];
        write!(self.o, "  ")?;
        self.print_block_id(bid)?;
        if !block.params.is_empty() {
            self.print_regs(" ( ", &block.params, " )")?;
        }
        writeln!(self.o, ":")?;

        for &instr in &block.instrs {
            self.print_instr(instr)?;
        }

        Ok(())
    }
    fn print_instr(&mut self, instr: Instr) -> io::Result<()> {
        write!(self.o, "    ")?;
        use Instr::*;

        match instr {
            Set(dst, value) => {
                self.print_assign(dst)?;
                self.print_value(value)?;
            }
            SetVarPtr(dst, var) => {
                self.print_assign(dst)?;
                write!(self.o, "var_addr ")?;
                self.print_var_id(var)?;
            }
            SetGlobalPtr(dst, global) => {
                self.print_assign(dst)?;
                write!(self.o, "global_addr ")?;
                self.print_global_id(global)?;
            }
            SetFunPtr(dst, fid) => {
                let name = &self.module[fid].name;
                self.print_assign(dst)?;
                write!(self.o, "fun_addr {name}")?;
            }
            SetArray(dst, args) => {
                self.print_assign(dst)?;
                self.print_args("[ ", args, " ]")?;
            }
            SetArraySplat(dst, value) => {
                self.print_assign(dst)?;
                write!(self.o, "[[ ")?;
                self.print_value(value)?;
                write!(self.o, " ]]")?;
            }
            SetRecord(dst, args) => {
                self.print_assign(dst)?;
                self.print_args("{ ", args, " }")?;
            }
            SetPoison(dst) => {
                self.print_assign(dst)?;
                write!(self.o, "poison")?;
            }

            Binary(op, dst, a, b) => self.print_binary(op, dst, a, b)?,
            Unary(op, dst, a) => self.print_unary(op, dst, a)?,
            Select { dst, c, a, b } => {
                self.print_assign(dst)?;
                self.print_value(c)?;
                write!(self.o, " ? ")?;
                self.print_value(a)?;
                write!(self.o, " : ")?;
                self.print_value(b)?;
            }

            Load { dst, ptr } => {
                self.print_assign(dst)?;
                write!(self.o, "load ")?;
                self.print_reg(ptr)?;
            }
            Store { ptr, value } => {
                write!(self.o, "store ")?;
                self.print_reg(ptr)?;
                write!(self.o, " <- ")?;
                self.print_value(value)?;
            }

            Jump(tgt) => {
                write!(self.o, "jump ")?;
                self.print_jump_target(tgt)?;
            }
            Branch(c, t, f) => {
                write!(self.o, "branch ")?;
                self.print_value(c)?;
                write!(self.o, ", ")?;
                self.print_jump_target(t)?;
                write!(self.o, ", ")?;
                self.print_jump_target(f)?;
            }
            Call { dst, fun, args } => {
                self.print_assign(dst)?;
                let name = &self.module[fun].name;
                write!(self.o, "call {name}")?;
                self.print_args(" ( ", args, " )")?;
            }
            Ret(src) => {
                write!(self.o, "ret ")?;
                self.print_value(src)?;
            }

            IndexArray {
                dst,
                ptr,
                elem,
                index,
            } => {
                self.print_assign(dst)?;
                write!(self.o, "index []")?;
                self.print_ty(elem)?;
                write!(self.o, ", ")?;
                self.print_reg(ptr)?;
                write!(self.o, ", ")?;
                self.print_value(index)?;
            }
            IndexRecord {
                dst,
                ptr,
                rec,
                index,
            } => {
                self.print_assign(dst)?;
                write!(self.o, "index ")?;
                self.print_ty(rec.into())?;
                write!(self.o, ", ")?;
                self.print_reg(ptr)?;
                write!(self.o, ", {index}")?;
            }
            GetMember { dst, rec, index } => {
                self.print_assign(dst)?;
                write!(self.o, "get_member ")?;
                self.print_reg(rec)?;
                write!(self.o, ", {index}")?;
            }

            SyscallX64Linux(dst, call_num, args) => {
                self.print_assign(dst)?;
                write!(self.o, "syscall ")?;
                self.print_value(call_num)?;
                self.print_args("( ", args, " )")?;
            }
            or => write!(self.o, "UNPRINTABLE {or:?}")?,
        }

        writeln!(self.o)?;
        Ok(())
    }
    fn print_binary(&mut self, op: Binary, dst: RegID, a: Value, b: Value) -> io::Result<()> {
        self.print_assign(dst)?;
        let name = match op {
            Binary::Add => "add",
            Binary::Sub => "sub",
            Binary::Mul => "mul",
            Binary::IDiv => "idiv",
            Binary::UDiv => "udiv",
            Binary::IMod => "imod",
            Binary::UMod => "umod",
            Binary::And => "and",
            Binary::Or => "or",
            Binary::Xor => "xor",
            Binary::Shl => "shl",
            Binary::Shr => "shr",
            Binary::Sar => "sar",
            Binary::Test(test) => match test {
                Test::Equal => "test.e",
                Test::NotEqual => "test.ne",
                Test::Above => "test.a",
                Test::AboveEqual => "test.ae",
                Test::Below => "test.b",
                Test::BelowEqual => "test.be",
                Test::Greater => "test.g",
                Test::GreaterEqual => "test.ge",
                Test::Less => "test.l",
                Test::LessEqual => "test.le",
            },
        };

        write!(self.o, "{name} ")?;
        self.print_value(a)?;
        write!(self.o, ", ")?;
        self.print_value(b)?;

        Ok(())
    }
    fn print_unary(&mut self, op: Unary, dst: RegID, a: Value) -> io::Result<()> {
        self.print_assign(dst)?;

        let name = match op {
            Unary::Neg => "neg",
            Unary::Not => "not",
            Unary::Sext => "sext",
            Unary::Zext => "zext",
            Unary::Trunc => "trunc",
            Unary::IntToPtr => "itp",
            Unary::PtrToInt => "pti",
            Unary::Freeze => "freeze",
        };

        write!(self.o, "{name} ")?;
        self.print_value(a)?;

        Ok(())
    }


    fn print_value(&mut self, value: Value) -> io::Result<()> {
        match value {
            Value::Void => write!(self.o, "void")?,
            Value::Bool(val) => write!(self.o, "{val}")?,
            Value::Int(val, _) => write!(self.o, "{val}")?,
            Value::Reg(reg) => self.print_reg(reg)?,
        }

        Ok(())
    }
    fn print_values(&mut self, prefix: &str, values: &[Value], suffix: &str) -> io::Result<()> {
        write!(self.o, "{prefix}")?;
        for (i, &reg) in values.iter().enumerate() {
            let last = i == values.len() - 1;
            self.print_value(reg)?;
            if !last {
                write!(self.o, ", ")?;
            }
        }

        write!(self.o, "{suffix}")?;

        Ok(())
    }
    fn print_jump_target(&mut self, tgt: JumpTarget) -> io::Result<()> {
        self.print_block_id(tgt.block)?;
        let empty = self.module[tgt.args].regs.is_empty();
        if !empty {
            self.print_args(" ( ", tgt.args, " ) ")?;
        }

        Ok(())
    }
    fn print_args(&mut self, prefix: &str, args: ArgsID, suffix: &str) -> io::Result<()> {
        let regs = &self.module[args].regs;
        self.print_values(prefix, regs, suffix)?;
        Ok(())
    }
    fn print_global_id(&mut self, gid: GlobalID) -> io::Result<()> {
        write!(self.o, "@{}", gid.0)?;
        Ok(())
    }
    fn print_block_id(&mut self, bid: BlockID) -> io::Result<()> {
        if !self.blocks.contains_key(&bid) {
            let i = self.blocks.len();
            self.blocks.insert(bid, i as u64);
        }
        let i = self.blocks[&bid];
        write!(self.o, "${i}")?;
        Ok(())
    }
    fn print_var_id(&mut self, var: VarID) -> io::Result<()> {
        if !self.vars.contains_key(&var) {
            let i = self.vars.len();
            self.vars.insert(var, i as u64);
        }

        let i = self.vars[&var];
        write!(self.o, "&{i}",)?;
        Ok(())
    }
    fn print_assign(&mut self, reg: RegID) -> io::Result<()> {
        self.print_reg(reg)?;
        write!(self.o, " = ")?;
        Ok(())
    }
    fn print_regs(&mut self, prefix: &str, regs: &[RegID], suffix: &str) -> io::Result<()> {
        write!(self.o, "{prefix}")?;
        for (i, &reg) in regs.iter().enumerate() {
            let last = i == regs.len() - 1;
            self.print_reg(reg)?;
            if !last {
                write!(self.o, ", ")?;
            }
        }

        write!(self.o, "{suffix}")?;

        Ok(())
    }
    fn print_reg(&mut self, reg: RegID) -> io::Result<()> {
        if !self.regs.contains_key(&reg) {
            let i = self.regs.len();
            self.regs.insert(reg, i as u64);
        }

        let i = self.regs[&reg];
        let ty = self.module[reg].ty;
        write!(self.o, "%{i} ")?;
        self.print_ty(ty)?;

        Ok(())
    }

    fn print_ty(&mut self, ty: Ty) -> io::Result<()> {
        match ty {
            Ty::Void => write!(self.o, "void")?,
            Ty::Bool => write!(self.o, "bool")?,
            Ty::Int(ity) => {
                let name = match ity {
                    ITy::I8 => "i8",
                    ITy::I16 => "i16",
                    ITy::I32 => "i32",
                    ITy::I64 => "i64",
                };
                write!(self.o, "{name}")?;
            }
            Ty::Ptr => write!(self.o, "ptr")?,
            Ty::Arr(arr_ty_id) => {
                let arr_ty = &self.module[arr_ty_id];
                let size = arr_ty.size;
                let elem = arr_ty.element;
                write!(self.o, "[{size}]")?;
                self.print_ty(elem)?;
            }
            Ty::Rec(rec_ty_id) => self.print_rec_ty_id(rec_ty_id)?,
        }

        Ok(())
    }
    fn print_tys(&mut self, prefix: &str, tys: &[Ty], suffix: &str) -> io::Result<()> {
        write!(self.o, "{prefix}")?;
        for (i, &ty) in tys.iter().enumerate() {
            let last = i == tys.len() - 1;
            self.print_ty(ty)?;
            if !last {
                write!(self.o, ", ")?;
            }
        }

        write!(self.o, "{suffix}")?;

        Ok(())
    }
    fn print_rec_ty_id(&mut self, rec_ty_id: RecTyID) -> io::Result<()> {
        write!(self.o, "#{}", rec_ty_id.0)?;
        Ok(())
    }
}
