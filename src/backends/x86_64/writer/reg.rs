use std::ops::Add;

use crate::backends::x86_64::writer::arg::Mem;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reg(RName, RSize);
impl Reg {
    pub fn with_name(self, name: RName) -> Self {
        self.1.with_name(name)
    }
    pub fn with_size(self, size: RSize) -> Self {
        self.0.with_size(size)
    }

    pub fn mem(self) -> Mem<'static> {
        Mem::new() + self
    }

    pub fn name(self) -> RName {
        self.0
    }
    pub fn size(self) -> RSize {
        self.1
    }
}
impl Add<RName> for Reg {
    type Output = Self;
    fn add(self, rhs: RName) -> Self::Output {
        self.with_name(rhs)
    }
}
impl Add<RSize> for Reg {
    type Output = Self;
    fn add(self, rhs: RSize) -> Self::Output {
        self.with_size(rhs)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum RName {
    A,
    B,
    C,
    D,
    DI,
    SI,
    BP,
    SP,
    R8,
    R9,
    R10,
    R11,
    R12,
    R13,
    R14,
    R15,
}
impl RName {
    pub fn with_size(self, size: RSize) -> Reg {
        Reg(self, size)
    }
}
impl Add<RSize> for RName {
    type Output = Reg;
    fn add(self, rhs: RSize) -> Self::Output {
        self.with_size(rhs)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum RSize {
    Byte,
    Word,
    Double,
    Quad,
}
impl RSize {
    pub fn with_name(self, name: RName) -> Reg {
        Reg(name, self)
    }
}
impl Add<RName> for RSize {
    type Output = Reg;
    fn add(self, rhs: RName) -> Self::Output {
        self.with_name(rhs)
    }
}

pub const AL: Reg = Reg(RName::A, RSize::Byte);
pub const AX: Reg = Reg(RName::A, RSize::Word);
pub const EAX: Reg = Reg(RName::A, RSize::Double);
pub const RAX: Reg = Reg(RName::A, RSize::Quad);
pub const BL: Reg = Reg(RName::B, RSize::Byte);
pub const BX: Reg = Reg(RName::B, RSize::Word);
pub const EBX: Reg = Reg(RName::B, RSize::Double);
pub const RBX: Reg = Reg(RName::B, RSize::Quad);
pub const CL: Reg = Reg(RName::C, RSize::Byte);
pub const CX: Reg = Reg(RName::C, RSize::Word);
pub const ECX: Reg = Reg(RName::C, RSize::Double);
pub const RCX: Reg = Reg(RName::C, RSize::Quad);
pub const DL: Reg = Reg(RName::D, RSize::Byte);
pub const DX: Reg = Reg(RName::D, RSize::Word);
pub const EDX: Reg = Reg(RName::D, RSize::Double);
pub const RDX: Reg = Reg(RName::D, RSize::Quad);
pub const DIL: Reg = Reg(RName::DI, RSize::Byte);
pub const DI: Reg = Reg(RName::DI, RSize::Word);
pub const EDI: Reg = Reg(RName::DI, RSize::Double);
pub const RDI: Reg = Reg(RName::DI, RSize::Quad);
pub const SIL: Reg = Reg(RName::SI, RSize::Byte);
pub const SI: Reg = Reg(RName::SI, RSize::Word);
pub const ESI: Reg = Reg(RName::SI, RSize::Double);
pub const RSI: Reg = Reg(RName::SI, RSize::Quad);
pub const BPL: Reg = Reg(RName::BP, RSize::Byte);
pub const BP: Reg = Reg(RName::BP, RSize::Word);
pub const EBP: Reg = Reg(RName::BP, RSize::Double);
pub const RBP: Reg = Reg(RName::BP, RSize::Quad);
pub const SPL: Reg = Reg(RName::SP, RSize::Byte);
pub const SP: Reg = Reg(RName::SP, RSize::Word);
pub const ESP: Reg = Reg(RName::SP, RSize::Double);
pub const RSP: Reg = Reg(RName::SP, RSize::Quad);
pub const R8B: Reg = Reg(RName::R8, RSize::Byte);
pub const R8W: Reg = Reg(RName::R8, RSize::Word);
pub const R8D: Reg = Reg(RName::R8, RSize::Double);
pub const R8: Reg = Reg(RName::R8, RSize::Quad);
pub const R9B: Reg = Reg(RName::R9, RSize::Byte);
pub const R9W: Reg = Reg(RName::R9, RSize::Word);
pub const R9D: Reg = Reg(RName::R9, RSize::Double);
pub const R9: Reg = Reg(RName::R9, RSize::Quad);
pub const R10B: Reg = Reg(RName::R10, RSize::Byte);
pub const R10W: Reg = Reg(RName::R10, RSize::Word);
pub const R10D: Reg = Reg(RName::R10, RSize::Double);
pub const R10: Reg = Reg(RName::R10, RSize::Quad);
pub const R11B: Reg = Reg(RName::R11, RSize::Byte);
pub const R11W: Reg = Reg(RName::R11, RSize::Word);
pub const R11D: Reg = Reg(RName::R11, RSize::Double);
pub const R11: Reg = Reg(RName::R11, RSize::Quad);
pub const R12B: Reg = Reg(RName::R12, RSize::Byte);
pub const R12W: Reg = Reg(RName::R12, RSize::Word);
pub const R12D: Reg = Reg(RName::R12, RSize::Double);
pub const R12: Reg = Reg(RName::R12, RSize::Quad);
pub const R13B: Reg = Reg(RName::R13, RSize::Byte);
pub const R13W: Reg = Reg(RName::R13, RSize::Word);
pub const R13D: Reg = Reg(RName::R13, RSize::Double);
pub const R13: Reg = Reg(RName::R13, RSize::Quad);
pub const R14B: Reg = Reg(RName::R14, RSize::Byte);
pub const R14W: Reg = Reg(RName::R14, RSize::Word);
pub const R14D: Reg = Reg(RName::R14, RSize::Double);
pub const R14: Reg = Reg(RName::R14, RSize::Quad);
pub const R15B: Reg = Reg(RName::R15, RSize::Byte);
pub const R15W: Reg = Reg(RName::R15, RSize::Word);
pub const R15D: Reg = Reg(RName::R15, RSize::Double);
pub const R15: Reg = Reg(RName::R15, RSize::Quad);
