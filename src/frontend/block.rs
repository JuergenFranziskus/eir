use std::ops::{Index, IndexMut};

use crate::frontend::{function::FunID, instruction::Instr, register::RegID};

pub struct Block {
    pub id: BlockID,
    pub fun: FunID,
    pub params: Vec<RegID>,
    pub instrs: Vec<Instr>,
}
impl Block {
    pub(crate) fn new(id: BlockID, fun: FunID) -> Self {
        Self {
            id,
            fun,
            params: Vec::new(),
            instrs: Vec::new(),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct BlockID(pub(crate) usize);
impl Index<BlockID> for Vec<Block> {
    type Output = Block;
    fn index(&self, index: BlockID) -> &Self::Output {
        &self[index.0]
    }
}
impl IndexMut<BlockID> for Vec<Block> {
    fn index_mut(&mut self, index: BlockID) -> &mut Self::Output {
        &mut self[index.0]
    }
}
