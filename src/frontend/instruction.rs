use std::ops::{Index, IndexMut};

use crate::frontend::{
    block::BlockID,
    function::FunID,
    global::GlobalID,
    register::{RegID, VarID},
    types::{ITy, RecTyID, Ty},
};

#[repr(align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Instr {
    Set(RegID, Value),
    SetVarPtr(RegID, VarID),
    SetGlobalPtr(RegID, GlobalID),
    SetFunPtr(RegID, FunID),
    SetArray(RegID, ArgsID),
    SetArraySplat(RegID, Value),
    SetRecord(RegID, ArgsID),
    SetPoison(RegID),

    Binary(Binary, RegID, Value, Value),
    Unary(Unary, RegID, Value),
    Select {
        dst: RegID,
        c: Value,
        a: Value,
        b: Value,
    },

    Load {
        dst: RegID,
        ptr: RegID,
    },
    Store {
        ptr: RegID,
        value: Value,
    },

    Jump(JumpTarget),
    Branch(Value, JumpTarget, JumpTarget),
    Call {
        dst: RegID,
        fun: FunID,
        args: ArgsID,
    },
    Ret(Value),

    IndexArray {
        dst: RegID,
        ptr: RegID,
        elem: Ty,
        index: Value,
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
        index: Value,
    },
    SetElement {
        dst: RegID,
        arr: RegID,
        index: Value,
        value: Value,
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
        value: Value,
    },

    SyscallX64Linux(RegID, Value, ArgsID),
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
    pub regs: Vec<Value>,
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


#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    Void,
    Reg(RegID),
    Bool(bool),
    Int(i64, ITy),
}
impl Value {
    pub fn as_reg(self) -> RegID {
        let Self::Reg(reg) = self else { panic!() };
        reg
    }
}
impl From<()> for Value {
    fn from(_value: ()) -> Self {
        Self::Void
    }
}
impl From<RegID> for Value {
    fn from(value: RegID) -> Self {
        Self::Reg(value)
    }
}
impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}
impl From<u8> for Value {
    fn from(value: u8) -> Self {
        Self::Int(value.into(), ITy::I8)
    }
}
impl From<i8> for Value {
    fn from(value: i8) -> Self {
        Self::Int(value.into(), ITy::I8)
    }
}
impl From<u16> for Value {
    fn from(value: u16) -> Self {
        Self::Int(value.into(), ITy::I16)
    }
}
impl From<i16> for Value {
    fn from(value: i16) -> Self {
        Self::Int(value.into(), ITy::I16)
    }
}
impl From<u32> for Value {
    fn from(value: u32) -> Self {
        Self::Int(value.into(), ITy::I32)
    }
}
impl From<i32> for Value {
    fn from(value: i32) -> Self {
        Self::Int(value.into(), ITy::I32)
    }
}
impl From<u64> for Value {
    fn from(value: u64) -> Self {
        Self::Int(value.cast_signed(), ITy::I64)
    }
}
impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Int(value, ITy::I64)
    }
}
