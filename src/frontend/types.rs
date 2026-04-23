use crate::{
    frontend::module::Module,
    layout::Layout,
    target::{Arch, Os, Target},
};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    Void,
    Bool,
    Int(ITy),
    Ptr,
    Arr(ArrTyID),
    Rec(RecTyID),
}
impl Ty {
    pub fn layout(self, module: &Module) -> Layout {
        match module.target() {
            Target::Hosted(Arch::X86_64, os) => self.layout_x86_64(module, Some(os)),
        }
    }
    fn layout_x86_64(self, module: &Module, os: Option<Os>) -> Layout {
        match self {
            Self::Void => Layout::new(0, 1),
            Self::Bool => Layout::new(1, 1),
            Self::Int(int) => int.layout_x86_64(module, os),
            Self::Ptr => Layout::new(8, 8),
            Self::Arr(arr_id) => {
                let arr_ty = module[arr_id];
                let base = arr_ty.element.layout(module);
                base.repeated(arr_ty.size).0.padded_to_align()
            }
            Self::Rec(rec_id) => {
                let rec_ty = &module[rec_id];
                let mut layout = Layout::new(0, 1);
                for member in &rec_ty.members {
                    let member_layout = member.layout(module);
                    layout.extend(member_layout);
                }
                layout.pad_to_align();
                layout
            }
        }
    }

    pub fn as_int(self) -> ITy {
        match self {
            Self::Int(int) => int,
            _ => panic!(),
        }
    }
}
impl From<ITy> for Ty {
    fn from(value: ITy) -> Self {
        Self::Int(value)
    }
}
impl From<ArrTyID> for Ty {
    fn from(value: ArrTyID) -> Self {
        Self::Arr(value)
    }
}
impl From<RecTyID> for Ty {
    fn from(value: RecTyID) -> Self {
        Self::Rec(value)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ITy {
    I8,
    I16,
    I32,
    I64,
}
impl ITy {
    pub fn layout(self, module: &Module) -> Layout {
        Ty::Int(self).layout(module)
    }
    fn layout_x86_64(self, _module: &Module, _os: Option<Os>) -> Layout {
        match self {
            ITy::I8 => Layout::new(1, 1),
            ITy::I16 => Layout::new(2, 2),
            ITy::I32 => Layout::new(4, 4),
            ITy::I64 => Layout::new(8, 8),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArrTy {
    pub size: u64,
    pub element: Ty,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArrTyID(pub(crate) usize);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RecTy {
    pub members: Vec<Ty>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RecTyID(pub(crate) usize);
