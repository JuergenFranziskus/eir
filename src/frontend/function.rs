use std::{
    collections::HashSet,
    ops::{Index, IndexMut},
};

use crate::frontend::{
    block::BlockID,
    register::{RegID, VarID},
    types::Ty,
};

pub struct Fun {
    pub id: FunID,
    pub name: String,
    pub cc: CallConv,
    pub params: Vec<RegID>,
    pub ret: Ty,
    pub regs: HashSet<RegID>,
    pub vars: HashSet<VarID>,

    pub blocks: HashSet<BlockID>,
    pub entry_block: Option<BlockID>,
}
impl Fun {
    pub(crate) fn new(id: FunID, name: String, ret: Ty) -> Self {
        Self {
            id,
            name,
            cc: CallConv::C,
            params: Vec::new(),
            ret,
            regs: HashSet::new(),
            vars: HashSet::new(),
            blocks: HashSet::new(),
            entry_block: None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct FunID(pub(crate) usize);
impl Index<FunID> for Vec<Fun> {
    type Output = Fun;

    fn index(&self, index: FunID) -> &Self::Output {
        &self[index.0]
    }
}
impl IndexMut<FunID> for Vec<Fun> {
    fn index_mut(&mut self, index: FunID) -> &mut Self::Output {
        &mut self[index.0]
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CallConv {
    Simple,
    C,
    SysVEntry,
}
