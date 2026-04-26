use std::ops::{Index, IndexMut};

use crate::frontend::{instruction::Value, types::Ty};

pub struct Global {
    pub id: GlobalID,
    pub name: String,
    pub ty: Ty,
    pub mode: GlobalMode,
}
impl Global {
    pub(crate) fn new(id: GlobalID, name: impl Into<String>, ty: impl Into<Ty>) -> Self {
        Self {
            id,
            name: name.into(),
            ty: ty.into(),
            mode: GlobalMode::Extern,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct GlobalID(pub(crate) usize);
impl Index<GlobalID> for Vec<Global> {
    type Output = Global;
    fn index(&self, index: GlobalID) -> &Self::Output {
        &self[index.0]
    }
}
impl IndexMut<GlobalID> for Vec<Global> {
    fn index_mut(&mut self, index: GlobalID) -> &mut Self::Output {
        &mut self[index.0]
    }
}

pub enum GlobalMode {
    Extern,
    Define {
        export: bool,
        init: Option<GlobalInitializer>,
    },
}

pub enum GlobalInitializer {
    Value(Value),
    String(String),
}
impl<T: Into<Value>> From<T> for GlobalInitializer {
    fn from(value: T) -> Self {
        Self::Value(value.into())
    }
}
impl From<String> for GlobalInitializer {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}
impl From<&str> for GlobalInitializer {
    fn from(value: &str) -> Self {
        Self::String(value.into())
    }
}
impl From<&String> for GlobalInitializer {
    fn from(value: &String) -> Self {
        Self::String(value.into())
    }
}
