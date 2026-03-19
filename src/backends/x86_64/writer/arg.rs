use std::ops::Add;

use crate::backends::x86_64::writer::reg::{RSize, Reg};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Arg<'a> {
    Reg(Reg),
    Int(i64),
    Label(&'a str),
    Mem(Mem<'a>),
}
impl From<Reg> for Arg<'static> {
    fn from(value: Reg) -> Self {
        Self::Reg(value)
    }
}
impl From<u8> for Arg<'static> {
    fn from(value: u8) -> Self {
        Self::Int(value.into())
    }
}
impl From<u16> for Arg<'static> {
    fn from(value: u16) -> Self {
        Self::Int(value.into())
    }
}
impl From<u32> for Arg<'static> {
    fn from(value: u32) -> Self {
        Self::Int(value.into())
    }
}
impl From<u64> for Arg<'static> {
    fn from(value: u64) -> Self {
        Self::Int(value.cast_signed())
    }
}
impl From<i8> for Arg<'static> {
    fn from(value: i8) -> Self {
        Self::Int(value.into())
    }
}
impl From<i16> for Arg<'static> {
    fn from(value: i16) -> Self {
        Self::Int(value.into())
    }
}
impl From<i32> for Arg<'static> {
    fn from(value: i32) -> Self {
        Self::Int(value.into())
    }
}
impl From<i64> for Arg<'static> {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}
impl<'a> From<&'a str> for Arg<'a> {
    fn from(value: &'a str) -> Self {
        Self::Label(value)
    }
}
impl<'a> From<&'a String> for Arg<'a> {
    fn from(value: &'a String) -> Self {
        Self::Label(value)
    }
}
impl<'a> From<Mem<'a>> for Arg<'a> {
    fn from(value: Mem<'a>) -> Self {
        Self::Mem(value)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Mem<'a> {
    pub base: Option<Reg>,
    pub index: Option<(Reg, Scale)>,
    pub offset: i64,
    pub label: Option<&'a str>,
    pub size: Option<ArgSize>,
}
impl Mem<'static> {
    pub fn new() -> Self {
        Self {
            base: None,
            index: None,
            offset: 0,
            label: None,
            size: None,
        }
    }
}
impl<'a> Mem<'a> {
    pub fn with_base(mut self, base: Reg) -> Self {
        self.base = Some(base);
        self
    }
    pub fn with_index(mut self, index: Reg) -> Self {
        self.index = Some((index, Scale::One));
        self
    }
    pub fn with_scaled_index(mut self, index: Reg, scale: Scale) -> Self {
        self.index = Some((index, scale));
        self
    }
    pub fn with_label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }
    pub fn with_size(mut self, size: impl Into<ArgSize>) -> Self {
        self.size = Some(size.into());
        self
    }
}
impl<'a> Add<Reg> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: Reg) -> Self::Output {
        match (self.base, self.index) {
            (None, _) => self.with_base(rhs),
            (Some(_), None) => self.with_index(rhs),
            (Some(_), Some(_)) => panic!(),
        }
    }
}
impl<'a> Add<(Reg, Scale)> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: (Reg, Scale)) -> Self::Output {
        assert!(self.index.is_none());
        self.with_scaled_index(rhs.0, rhs.1)
    }
}
impl<'a> Add<&'a str> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: &'a str) -> Self::Output {
        assert!(self.label.is_none());
        self.with_label(rhs)
    }
}
impl<'a> Add<&'a String> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: &'a String) -> Self::Output {
        assert!(self.label.is_none());
        self.with_label(rhs)
    }
}
impl<'a> Add<ArgSize> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: ArgSize) -> Self::Output {
        assert!(self.size.is_none());
        self.with_size(rhs)
    }
}
impl<'a> Add<RSize> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: RSize) -> Self::Output {
        self + Into::<ArgSize>::into(rhs)
    }
}
impl<'a> Add<u8> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: u8) -> Self::Output {
        self + Into::<i64>::into(rhs)
    }
}
impl<'a> Add<u16> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: u16) -> Self::Output {
        self + Into::<i64>::into(rhs)
    }
}
impl<'a> Add<u32> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: u32) -> Self::Output {
        self + Into::<i64>::into(rhs)
    }
}
impl<'a> Add<u64> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: u64) -> Self::Output {
        self + rhs.cast_signed()
    }
}
impl<'a> Add<i8> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: i8) -> Self::Output {
        self + Into::<i64>::into(rhs)
    }
}
impl<'a> Add<i16> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: i16) -> Self::Output {
        self + Into::<i64>::into(rhs)
    }
}
impl<'a> Add<i32> for Mem<'a> {
    type Output = Self;
    fn add(self, rhs: i32) -> Self::Output {
        self + Into::<i64>::into(rhs)
    }
}
impl<'a> Add<i64> for Mem<'a> {
    type Output = Self;
    fn add(mut self, rhs: i64) -> Self::Output {
        self.offset = self.offset.wrapping_add(rhs);
        self
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Scale {
    One,
    Two,
    Four,
    Eight,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ArgSize {
    Byte,
    Word,
    Double,
    Quad,
}
impl From<RSize> for ArgSize {
    fn from(value: RSize) -> Self {
        match value {
            RSize::Byte => Self::Byte,
            RSize::Word => Self::Word,
            RSize::Double => Self::Double,
            RSize::Quad => Self::Quad,
        }
    }
}
