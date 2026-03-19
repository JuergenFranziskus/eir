use std::ops::{Index, IndexMut};

use crate::frontend::{
    block::BlockID,
    function::FunID,
    global::GlobalID,
    register::{RegID, VarID},
    types::{RecTyID, Ty},
};

#[repr(align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Instr {
    SetVoid(RegID),
    SetBool(RegID, bool),
    SetInt(RegID, i64),
    SetVarPtr(RegID, VarID),
    SetGlobalPtr(RegID, GlobalID),
    SetFunPtr(RegID, FunID),
    SetArray(RegID, ArgsID),
    SetArraySplat(RegID, RegID, u64),
    SetRecord(RegID, ArgsID),
    SetPoison(RegID),

    Binary(Binary, RegID, RegID, RegID),
    Unary(Unary, RegID, RegID),
    Select {
        dst: RegID,
        c: RegID,
        a: RegID,
        b: RegID,
    },

    Load {
        dst: RegID,
        ptr: RegID,
    },
    Store {
        ptr: RegID,
        value: RegID,
    },

    Jump(JumpTarget),
    Branch(RegID, JumpTarget, JumpTarget),
    Call {
        dst: RegID,
        fun: FunID,
        args: ArgsID,
    },
    Ret(RegID),

    IndexArray {
        dst: RegID,
        ptr: RegID,
        elem: Ty,
        index: RegID,
    },
    IndexRecord {
        dst: RegID,
        ptr: RegID,
        rec: RecTyID,
        index: u64,
    },

    GetElement {
        dst: RegID,
        arr: RegID,
        index: RegID,
    },
    SetElement {
        dst: RegID,
        arr: RegID,
        index: RegID,
        value: RegID,
    },
    GetMember {
        dst: RegID,
        rec: RegID,
        index: u64,
    },
    SetMember {
        dst: RegID,
        rec: RegID,
        index: u64,
        value: RegID,
    },

    SyscallX64Linux(RegID, RegID, ArgsID),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Binary {
    Add,
    Sub,
    Mul,
    IDiv,
    UDiv,
    IMod,
    UMod,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Sar,
    Test(Test),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Unary {
    Neg,
    Not,
    Sext,
    Zext,
    Trunc,
    IntToPtr,
    PtrToInt,
    Freeze,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Test {
    Equal,
    NotEqual,
    Above,
    AboveEqual,
    Below,
    BelowEqual,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,
}

pub struct Args {
    pub id: ArgsID,
    pub regs: Vec<RegID>,
}
impl Args {
    pub(crate) fn new(id: ArgsID) -> Self {
        Self {
            id,
            regs: Vec::new(),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArgsID(pub(crate) usize);
impl Index<ArgsID> for Vec<Args> {
    type Output = Args;

    fn index(&self, index: ArgsID) -> &Self::Output {
        &self[index.0]
    }
}
impl IndexMut<ArgsID> for Vec<Args> {
    fn index_mut(&mut self, index: ArgsID) -> &mut Self::Output {
        &mut self[index.0]
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct JumpTarget {
    pub block: BlockID,
    pub args: ArgsID,
}
