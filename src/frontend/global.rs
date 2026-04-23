use std::ops::{Index, IndexMut};

use crate::frontend::types::Ty;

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
    Bool(bool),
    Int(i64),
    String(String),
}
impl From<bool> for GlobalInitializer {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}
impl From<u8> for GlobalInitializer {
    fn from(value: u8) -> Self {
        Self::Int(value.into())
    }
}
impl From<i8> for GlobalInitializer {
    fn from(value: i8) -> Self {
        Self::Int(value.into())
    }
}
impl From<u16> for GlobalInitializer {
    fn from(value: u16) -> Self {
        Self::Int(value.into())
    }
}
impl From<i16> for GlobalInitializer {
    fn from(value: i16) -> Self {
        Self::Int(value.into())
    }
}
impl From<u32> for GlobalInitializer {
    fn from(value: u32) -> Self {
        Self::Int(value.into())
    }
}
impl From<i32> for GlobalInitializer {
    fn from(value: i32) -> Self {
        Self::Int(value.into())
    }
}
impl From<u64> for GlobalInitializer {
    fn from(value: u64) -> Self {
        Self::Int(value.cast_signed())
    }
}
impl From<i64> for GlobalInitializer {
    fn from(value: i64) -> Self {
        Self::Int(value)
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
