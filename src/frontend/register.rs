use std::ops::{Index, IndexMut};

use crate::frontend::{function::FunID, types::Ty};

pub struct Reg {
    pub id: RegID,
    pub fun: FunID,
    pub ty: Ty,
}
impl Reg {
    pub(crate) fn new(id: RegID, fun: FunID, ty: Ty) -> Self {
        Self { id, fun, ty }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RegID(pub(crate) usize);
impl Index<RegID> for Vec<Reg> {
    type Output = Reg;

    fn index(&self, index: RegID) -> &Self::Output {
        &self[index.0]
    }
}
impl IndexMut<RegID> for Vec<Reg> {
    fn index_mut(&mut self, index: RegID) -> &mut Self::Output {
        &mut self[index.0]
    }
}

pub struct Var {
    pub id: VarID,
    pub fun: FunID,
    pub ty: Ty,
}
impl Var {
    pub(crate) fn new(id: VarID, fun: FunID, ty: Ty) -> Self {
        Self { id, fun, ty }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct VarID(pub(crate) usize);
impl Index<VarID> for Vec<Var> {
    type Output = Var;

    fn index(&self, index: VarID) -> &Self::Output {
        &self[index.0]
    }
}
impl IndexMut<VarID> for Vec<Var> {
    fn index_mut(&mut self, index: VarID) -> &mut Self::Output {
        &mut self[index.0]
    }
}
