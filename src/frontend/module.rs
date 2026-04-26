use std::ops::Index;

use crate::{
    frontend::{
        block::{Block, BlockID},
        function::{CallConv, Fun, FunID},
        global::{Global, GlobalID, GlobalInitializer, GlobalMode},
        instruction::{Args, ArgsID, Instr, Value},
        register::{Reg, RegID, Var, VarID},
        types::{ArrTy, ArrTyID, RecTy, RecTyID, Ty},
    },
    target::Target,
};

pub struct Module {
    target: Target,
    arr_tys: Vec<ArrTy>,
    rec_tys: Vec<RecTy>,
    funs: Vec<Fun>,
    regs: Vec<Reg>,
    vars: Vec<Var>,

    blocks: Vec<Block>,
    args: Vec<Args>,

    globals: Vec<Global>,
}
impl Module {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            arr_tys: Vec::new(),
            rec_tys: Vec::new(),
            funs: Vec::new(),
            regs: Vec::new(),
            vars: Vec::new(),
            blocks: Vec::new(),
            args: Vec::new(),
            globals: Vec::new(),
        }
    }

    pub fn target(&self) -> Target {
        self.target
    }
    pub fn rec_tys(&self) -> impl Iterator<Item = RecTyID> {
        (0..self.rec_tys.len()).map(|i| RecTyID(i))
    }
    pub fn funs(&self) -> impl Iterator<Item = FunID> {
        (0..self.funs.len()).map(|i| FunID(i))
    }
    pub fn globals(&self) -> impl Iterator<Item = GlobalID> {
        (0..self.globals.len()).map(|i| GlobalID(i))
    }

    pub fn add_arr_ty(&mut self, size: u64, element: impl Into<Ty>) -> ArrTyID {
        let arr_ty = ArrTy {
            size,
            element: element.into(),
        };
        for (i, ty) in self.arr_tys.iter().enumerate() {
            if &arr_ty == ty {
                return ArrTyID(i);
            }
        }

        let id = ArrTyID(self.arr_tys.len());
        self.arr_tys.push(arr_ty);
        id
    }
    pub fn add_rec_ty(&mut self, members: Vec<Ty>) -> RecTyID {
        let rec_ty = RecTy { members };
        for (i, ty) in self.rec_tys.iter().enumerate() {
            if &rec_ty == ty {
                return RecTyID(i);
            }
        }

        let id = RecTyID(self.rec_tys.len());
        self.rec_tys.push(rec_ty);
        id
    }
    pub fn add_fun(&mut self, name: impl Into<String>, ret: impl Into<Ty>) -> FunID {
        let name = name.into();
        let ret = ret.into();

        let id = FunID(self.funs.len());
        let fun = Fun::new(id, name, ret);
        self.funs.push(fun);

        id
    }
    pub fn add_reg(&mut self, fun: FunID, ty: impl Into<Ty>) -> RegID {
        let ty = ty.into();
        let id = RegID(self.regs.len());
        let reg = Reg::new(id, fun, ty);
        self.regs.push(reg);
        self.funs[fun].regs.insert(id);
        id
    }
    pub fn add_param(&mut self, fun: FunID, reg: RegID) {
        assert_eq!(self[reg].fun, fun);
        self.funs[fun].params.push(reg);
    }
    pub fn add_var(&mut self, fun: FunID, ty: impl Into<Ty>) -> VarID {
        let ty = ty.into();
        let id = VarID(self.vars.len());
        let var = Var::new(id, fun, ty);
        self.vars.push(var);
        self.funs[fun].vars.insert(id);
        id
    }
    pub fn set_cc(&mut self, fun: FunID, cc: CallConv) {
        self.funs[fun].cc = cc;
    }
    pub fn set_entry_block(&mut self, fun: FunID, block: BlockID) {
        assert_eq!(self[block].fun, fun);
        self.funs[fun].entry_block = Some(block);
    }

    pub fn add_block(&mut self, fun: FunID) -> BlockID {
        let id = BlockID(self.blocks.len());
        let block = Block::new(id, fun);
        self.blocks.push(block);
        self.funs[fun].blocks.insert(id);
        id
    }
    pub fn add_block_param(&mut self, block: BlockID, reg: RegID) {
        assert_eq!(self[block].fun, self[reg].fun);
        self.blocks[block].params.push(reg);
    }
    pub fn add_instr(&mut self, block: BlockID, instr: Instr) {
        self.blocks[block].instrs.push(instr);
    }

    pub fn add_args(&mut self) -> ArgsID {
        let id = ArgsID(self.args.len());
        let regs = Args::new(id);
        self.args.push(regs);
        id
    }
    pub fn add_arg(&mut self, regs: ArgsID, reg: Value) {
        self.args[regs].regs.push(reg);
    }

    pub fn add_global(&mut self, name: impl Into<String>, ty: impl Into<Ty>) -> GlobalID {
        let id = GlobalID(self.globals.len());
        let global = Global::new(id, name, ty);
        self.globals.push(global);
        id
    }
    pub fn set_global_uninitialized(&mut self, global: GlobalID, export: bool) {
        self.globals[global].mode = GlobalMode::Define { export, init: None };
    }
    pub fn set_global_initialized(
        &mut self,
        global: GlobalID,
        export: bool,
        init: impl Into<GlobalInitializer>,
    ) {
        self.globals[global].mode = GlobalMode::Define {
            export,
            init: Some(init.into()),
        };
    }
}
impl Index<ArrTyID> for Module {
    type Output = ArrTy;

    fn index(&self, index: ArrTyID) -> &Self::Output {
        &self.arr_tys[index.0]
    }
}
impl Index<RecTyID> for Module {
    type Output = RecTy;

    fn index(&self, index: RecTyID) -> &Self::Output {
        &self.rec_tys[index.0]
    }
}
impl Index<FunID> for Module {
    type Output = Fun;

    fn index(&self, index: FunID) -> &Self::Output {
        &self.funs[index]
    }
}
impl Index<RegID> for Module {
    type Output = Reg;
    fn index(&self, index: RegID) -> &Self::Output {
        &self.regs[index]
    }
}
impl Index<ArgsID> for Module {
    type Output = Args;

    fn index(&self, index: ArgsID) -> &Self::Output {
        &self.args[index]
    }
}
impl Index<VarID> for Module {
    type Output = Var;

    fn index(&self, index: VarID) -> &Self::Output {
        &self.vars[index]
    }
}
impl Index<BlockID> for Module {
    type Output = Block;
    fn index(&self, index: BlockID) -> &Self::Output {
        &self.blocks[index]
    }
}
impl Index<GlobalID> for Module {
    type Output = Global;
    fn index(&self, index: GlobalID) -> &Self::Output {
        &self.globals[index]
    }
}
