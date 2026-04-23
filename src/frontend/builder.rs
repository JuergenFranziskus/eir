use std::ops::Index;

use crate::frontend::{
    block::{Block, BlockID},
    function::{CallConv, Fun, FunID},
    global::{GlobalID, GlobalInitializer},
    instruction::{Args, ArgsID, Binary, Instr, JumpTarget, Test, Unary},
    module::Module,
    register::{Reg, RegID, Var, VarID},
    types::{ArrTy, ArrTyID, ITy, RecTy, RecTyID, Ty},
};

pub struct Builder<'a> {
    module: &'a mut Module,
    fun: Option<FunID>,
    block: Option<BlockID>,
}
impl<'a> Builder<'a> {
    pub fn new(module: &'a mut Module) -> Self {
        Self {
            module,
            fun: None,
            block: None,
        }
    }

    pub fn select_fun(&mut self, fun: FunID) {
        self.fun = Some(fun);
        self.block = None;
    }
    pub fn select_block(&mut self, block: BlockID) {
        let fun = self.module[block].fun;
        assert_eq!(Some(fun), self.fun);
        self.block = Some(block);
    }

    pub fn create_arr_ty(&mut self, element: impl Into<Ty>, size: u64) -> ArrTyID {
        self.module.add_arr_ty(size, element)
    }
    pub fn create_rec_ty(&mut self, members: Vec<Ty>) -> RecTyID {
        self.module.add_rec_ty(members)
    }
    pub fn create_fun(&mut self, name: impl Into<String>, ret: impl Into<Ty>) -> FunID {
        self.module.add_fun(name, ret)
    }
    pub fn create_reg(&mut self, fun: FunID, ty: impl Into<Ty>) -> RegID {
        self.module.add_reg(fun, ty)
    }
    pub fn create_param(&mut self, fun: FunID, reg: RegID) {
        self.module.add_param(fun, reg);
    }
    pub fn create_new_param(&mut self, fun: FunID, ty: impl Into<Ty>) -> RegID {
        let reg = self.create_reg(fun, ty);
        self.create_param(fun, reg);
        reg
    }
    pub fn create_var(&mut self, fun: FunID, ty: impl Into<Ty>) -> VarID {
        self.module.add_var(fun, ty)
    }
    pub fn set_fun_cc(&mut self, fun: FunID, cc: CallConv) {
        self.module.set_cc(fun, cc);
    }
    pub fn set_fun_entry_point(&mut self, fun: FunID, block: BlockID) {
        self.module.set_entry_block(fun, block);
    }
    pub fn create_block(&mut self, fun: FunID) -> BlockID {
        self.module.add_block(fun)
    }
    pub fn create_block_param(&mut self, block: BlockID, reg: RegID) {
        self.module.add_block_param(block, reg);
    }
    pub fn create_new_block_param(&mut self, block: BlockID, ty: impl Into<Ty>) -> RegID {
        let fun = self.module[block].fun;
        let reg = self.create_reg(fun, ty);
        self.create_block_param(block, reg);
        reg
    }
    pub fn create_args(&mut self) -> ArgsID {
        self.module.add_args()
    }
    pub fn create_arg(&mut self, args: ArgsID, reg: RegID) {
        self.module.add_arg(args, reg);
    }
    pub fn create_global(&mut self, name: impl Into<String>, ty: impl Into<Ty>) -> GlobalID {
        self.module.add_global(name, ty)
    }
    pub fn set_global_uninitialized(&mut self, global: GlobalID, export: bool) {
        self.module.set_global_uninitialized(global, export);
    }
    pub fn set_global_initialized(
        &mut self,
        global: GlobalID,
        export: bool,
        init: impl Into<GlobalInitializer>,
    ) {
        self.module.set_global_initialized(global, export, init);
    }

    pub fn add_reg(&mut self, ty: impl Into<Ty>) -> RegID {
        let fun = self.fun.unwrap();
        self.module.add_reg(fun, ty)
    }
    pub fn add_param(&mut self, reg: RegID) {
        let fun = self.fun.unwrap();
        self.create_param(fun, reg);
    }
    pub fn add_new_param(&mut self, ty: impl Into<Ty>) -> RegID {
        let reg = self.add_reg(ty);
        self.add_param(reg);
        reg
    }
    pub fn add_var(&mut self, ty: impl Into<Ty>) -> VarID {
        let fun = self.fun.unwrap();
        self.create_var(fun, ty)
    }
    pub fn set_cc(&mut self, cc: CallConv) {
        let fun = self.fun.unwrap();
        self.set_fun_cc(fun, cc);
    }
    pub fn set_entry_point(&mut self, block: BlockID) {
        let fun = self.fun.unwrap();
        self.set_fun_entry_point(fun, block);
    }
    pub fn add_block(&mut self) -> BlockID {
        let fun = self.fun.unwrap();
        self.create_block(fun)
    }
    pub fn add_block_param(&mut self, reg: RegID) {
        let block = self.block.unwrap();
        self.create_block_param(block, reg);
    }
    pub fn add_new_block_param(&mut self, ty: impl Into<Ty>) -> RegID {
        let block = self.block.unwrap();
        self.create_new_block_param(block, ty)
    }

    fn add_instr(&mut self, instr: Instr) {
        let block = self.block.unwrap();
        self.module.add_instr(block, instr);
    }
    fn make_value(&mut self, value: impl Into<Value>, want_ty: Option<Ty>) -> RegID {
        let v: Value = value.into();
        match v {
            Value::Void => {
                let reg = self.add_reg(Ty::Void);
                self.add_instr(Instr::SetVoid(reg));
                reg
            }
            Value::Reg(reg_id) => reg_id,
            Value::Bool(val) => {
                let reg = self.add_reg(Ty::Bool);
                self.add_instr(Instr::SetBool(reg, val));
                reg
            }
            Value::Int(val, ity) => {
                let ity = if let Some(Ty::Int(ity)) = want_ty {
                    ity
                } else {
                    ity
                };
                let reg = self.add_reg(ity);
                self.add_instr(Instr::SetInt(reg, val));
                reg
            }
        }
    }
    fn add_int_int_instr(&mut self, op: Binary, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        let a = self.make_value(a, None);
        let b = self.make_value(b, Some(self.module[a].ty));
        let Ty::Int(ty) = self.module[a].ty else {
            panic!()
        };
        let dst = self.add_reg(ty);

        self.add_instr(Instr::Binary(op, dst, a, b));

        dst
    }
    fn add_test_instr(&mut self, cc: Test, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        let a = self.make_value(a, None);
        let b = self.make_value(b, Some(self.module[a].ty));
        let dst = self.add_reg(Ty::Bool);

        self.add_instr(Instr::Binary(Binary::Test(cc), dst, a, b));

        dst
    }
    fn add_int_instr(&mut self, op: Unary, a: impl Into<Value>) -> RegID {
        let a = self.make_value(a, None);
        let Ty::Int(ty) = self.module[a].ty else {
            panic!()
        };
        let dst = self.add_reg(ty);
        self.add_instr(Instr::Unary(op, dst, a));
        dst
    }
    fn add_cast_instr(&mut self, to: impl Into<Ty>, op: Unary, a: impl Into<Value>) -> RegID {
        let a = self.make_value(a, None);
        let dst = self.add_reg(to);
        self.add_instr(Instr::Unary(op, dst, a));
        dst
    }
    fn make_values(&mut self, values: impl Into<Values>) -> ArgsID {
        let args = self.create_args();
        for arg in values.into().0 {
            let reg = self.make_value(arg, None);
            self.create_arg(args, reg);
        }

        args
    }
    fn make_branch_target(&mut self, target: impl Into<BranchTarget>) -> JumpTarget {
        let target: BranchTarget = target.into();
        let block = target.block;
        let args = self.make_values(target.args);

        JumpTarget { block, args }
    }

    pub fn set(&mut self, value: impl Into<Value>) -> RegID {
        self.make_value(value, None)
    }
    pub fn set_var_ptr(&mut self, var: VarID) -> RegID {
        let dst = self.add_reg(Ty::Ptr);
        self.add_instr(Instr::SetVarPtr(dst, var));
        dst
    }
    pub fn set_global_ptr(&mut self, global: GlobalID) -> RegID {
        let dst = self.add_reg(Ty::Ptr);
        self.add_instr(Instr::SetGlobalPtr(dst, global));
        dst
    }
    pub fn set_fun_ptr(&mut self, fun: FunID) -> RegID {
        let dst = self.add_reg(Ty::Ptr);
        self.add_instr(Instr::SetFunPtr(dst, fun));
        dst
    }
    pub fn set_array(&mut self, values: impl Into<Values>) -> RegID {
        let values = self.make_values(values);
        let first = self.module[values].regs[0];
        let ty = self.module[first].ty;
        let dst = self.add_reg(ty);
        self.add_instr(Instr::SetArray(dst, values));
        dst
    }
    pub fn set_array_splat(&mut self, value: impl Into<Value>, size: u64) -> RegID {
        let value = self.make_value(value, None);
        let ty = self.module[value].ty;
        let arr_ty = self.module.add_arr_ty(size, ty);
        let dst = self.add_reg(arr_ty);
        self.add_instr(Instr::SetArraySplat(dst, value, size));
        dst
    }
    pub fn set_record(&mut self, rec_ty: RecTyID, values: impl Into<Values>) -> RegID {
        let dst = self.add_reg(rec_ty);
        let values = self.make_values(values);
        self.add_instr(Instr::SetRecord(dst, values));
        dst
    }
    pub fn set_poison(&mut self, ty: impl Into<Ty>) -> RegID {
        let dst = self.add_reg(ty);
        self.add_instr(Instr::SetPoison(dst));
        dst
    }

    pub fn add(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::Add, a, b)
    }
    pub fn sub(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::Sub, a, b)
    }
    pub fn mul(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::Mul, a, b)
    }
    pub fn idiv(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::IDiv, a, b)
    }
    pub fn udiv(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::UDiv, a, b)
    }
    pub fn imod(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::IMod, a, b)
    }
    pub fn umod(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::UMod, a, b)
    }
    pub fn and(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::And, a, b)
    }
    pub fn or(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::Or, a, b)
    }
    pub fn xor(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::Xor, a, b)
    }
    pub fn shl(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::Shl, a, b)
    }
    pub fn shr(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::Shr, a, b)
    }
    pub fn sar(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_int_int_instr(Binary::Sar, a, b)
    }
    pub fn test_eq(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_test_instr(Test::Equal, a, b)
    }
    pub fn test_ne(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_test_instr(Test::NotEqual, a, b)
    }
    pub fn test_a(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_test_instr(Test::Above, a, b)
    }
    pub fn test_ae(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_test_instr(Test::AboveEqual, a, b)
    }
    pub fn test_b(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_test_instr(Test::Below, a, b)
    }
    pub fn test_be(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_test_instr(Test::BelowEqual, a, b)
    }
    pub fn test_g(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_test_instr(Test::Greater, a, b)
    }
    pub fn test_ge(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_test_instr(Test::GreaterEqual, a, b)
    }
    pub fn test_l(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_test_instr(Test::Less, a, b)
    }
    pub fn test_le(&mut self, a: impl Into<Value>, b: impl Into<Value>) -> RegID {
        self.add_test_instr(Test::LessEqual, a, b)
    }

    pub fn neg(&mut self, a: impl Into<Value>) -> RegID {
        self.add_int_instr(Unary::Neg, a)
    }
    pub fn not(&mut self, a: impl Into<Value>) -> RegID {
        self.add_int_instr(Unary::Neg, a)
    }
    pub fn sext(&mut self, to: ITy, a: impl Into<Value>) -> RegID {
        self.add_cast_instr(to, Unary::Sext, a)
    }
    pub fn zext(&mut self, to: ITy, a: impl Into<Value>) -> RegID {
        self.add_cast_instr(to, Unary::Zext, a)
    }
    pub fn trunc(&mut self, to: ITy, a: impl Into<Value>) -> RegID {
        self.add_cast_instr(to, Unary::Trunc, a)
    }
    pub fn int_to_ptr(&mut self, a: impl Into<Value>) -> RegID {
        self.add_cast_instr(Ty::Ptr, Unary::IntToPtr, a)
    }
    pub fn ptr_to_int(&mut self, to: ITy, a: RegID) -> RegID {
        self.add_cast_instr(to, Unary::PtrToInt, a)
    }
    pub fn freeze(&mut self, a: RegID) -> RegID {
        let ty = self.module[a].ty;
        let dst = self.add_reg(ty);
        self.add_instr(Instr::Unary(Unary::Freeze, dst, a));
        dst
    }

    pub fn select(
        &mut self,
        c: impl Into<Value>,
        a: impl Into<Value>,
        b: impl Into<Value>,
    ) -> RegID {
        let a = self.make_value(a, Some(Ty::Bool));
        let b = self.make_value(b, None);
        let c = self.make_value(c, Some(self.module[b].ty));
        let ty = self.module[a].ty;
        let dst = self.add_reg(ty);
        self.add_instr(Instr::Select { dst, c, a, b });
        dst
    }

    pub fn load(&mut self, ty: impl Into<Ty>, ptr: RegID) -> RegID {
        let dst = self.add_reg(ty);
        self.add_instr(Instr::Load { dst, ptr });
        dst
    }
    pub fn store(&mut self, ptr: RegID, value: impl Into<Value>) {
        let value = self.make_value(value, None);
        self.add_instr(Instr::Store { ptr, value });
    }

    pub fn jump(&mut self, target: impl Into<BranchTarget>) {
        let target = self.make_branch_target(target);
        self.add_instr(Instr::Jump(target));
    }
    pub fn branch(
        &mut self,
        c: impl Into<Value>,
        t: impl Into<BranchTarget>,
        f: impl Into<BranchTarget>,
    ) {
        let c = self.make_value(c, Some(Ty::Bool));
        let t = self.make_branch_target(t);
        let f = self.make_branch_target(f);
        self.add_instr(Instr::Branch(c, t, f));
    }
    pub fn call(&mut self, fun: FunID, args: impl Into<Values>) -> RegID {
        let args = self.make_values(args);
        let ret = self.module[fun].ret;
        let dst = self.add_reg(ret);
        self.add_instr(Instr::Call { dst, fun, args });
        dst
    }
    pub fn ret(&mut self, value: impl Into<Value>) {
        let value = self.make_value(value, None);
        self.add_instr(Instr::Ret(value))
    }

    pub fn index_array(
        &mut self,
        ptr: RegID,
        elem: impl Into<Ty>,
        index: impl Into<Value>,
    ) -> RegID {
        let elem = elem.into();
        let index = self.make_value(index, None);
        let dst = self.add_reg(Ty::Ptr);
        self.add_instr(Instr::IndexArray {
            dst,
            ptr,
            elem,
            index,
        });
        dst
    }
    pub fn index_record(&mut self, ptr: RegID, rec_ty: RecTyID, index: u64) -> RegID {
        let dst = self.add_reg(Ty::Ptr);
        self.add_instr(Instr::IndexRecord {
            dst,
            ptr,
            rec: rec_ty,
            index,
        });
        dst
    }

    pub fn get_element(&mut self, array: RegID, index: impl Into<Value>) -> RegID {
        let index = self.make_value(index, None);
        let Ty::Arr(ty) = self.module[array].ty else {
            panic!()
        };
        let elem = self.module[ty].element;
        let dst = self.add_reg(elem);
        self.add_instr(Instr::GetElement {
            dst,
            arr: array,
            index,
        });
        dst
    }
    pub fn set_element(
        &mut self,
        array: RegID,
        index: impl Into<Value>,
        value: impl Into<Value>,
    ) -> RegID {
        let value = self.make_value(value, None);
        let index = self.make_value(index, None);
        let Ty::Arr(ty) = self.module[array].ty else {
            panic!()
        };
        let dst = self.add_reg(ty);
        self.add_instr(Instr::SetElement {
            dst,
            arr: array,
            index,
            value,
        });
        dst
    }
    pub fn get_member(&mut self, record: RegID, index: u64) -> RegID {
        let Ty::Rec(ty) = self.module[record].ty else {
            panic!()
        };
        let members = &self.module[ty].members;
        let member = members[index as usize];
        let dst = self.add_reg(member);
        self.add_instr(Instr::GetMember {
            dst,
            rec: record,
            index,
        });
        dst
    }
    pub fn set_member(&mut self, record: RegID, index: u64, value: impl Into<Value>) -> RegID {
        let value = self.make_value(value, None);
        let Ty::Rec(ty) = self.module[record].ty else {
            panic!()
        };
        let dst = self.add_reg(ty);
        self.add_instr(Instr::SetMember {
            dst,
            rec: record,
            index,
            value,
        });
        dst
    }

    pub fn syscall_x64_linux(
        &mut self,
        ty: impl Into<Ty>,
        call_id: impl Into<Value>,
        args: impl Into<Values>,
    ) -> RegID {
        let dst = self.add_reg(ty);
        let call_id = self.make_value(call_id, None);
        let args = self.make_values(args);
        self.add_instr(Instr::SyscallX64Linux(dst, call_id, args));
        dst
    }
}
impl<'a> Index<ArrTyID> for Builder<'a> {
    type Output = ArrTy;

    fn index(&self, index: ArrTyID) -> &Self::Output {
        &self.module[index]
    }
}
impl<'a> Index<RecTyID> for Builder<'a> {
    type Output = RecTy;

    fn index(&self, index: RecTyID) -> &Self::Output {
        &self.module[index]
    }
}
impl<'a> Index<FunID> for Builder<'a> {
    type Output = Fun;

    fn index(&self, index: FunID) -> &Self::Output {
        &self.module[index]
    }
}
impl<'a> Index<RegID> for Builder<'a> {
    type Output = Reg;
    fn index(&self, index: RegID) -> &Self::Output {
        &self.module[index]
    }
}
impl<'a> Index<ArgsID> for Builder<'a> {
    type Output = Args;

    fn index(&self, index: ArgsID) -> &Self::Output {
        &self.module[index]
    }
}
impl<'a> Index<VarID> for Builder<'a> {
    type Output = Var;

    fn index(&self, index: VarID) -> &Self::Output {
        &self.module[index]
    }
}
impl<'a> Index<BlockID> for Builder<'a> {
    type Output = Block;
    fn index(&self, index: BlockID) -> &Self::Output {
        &self.module[index]
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    Void,
    Reg(RegID),
    Bool(bool),
    Int(i64, ITy),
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

pub struct Values(Vec<Value>);
impl From<()> for Values {
    fn from(value: ()) -> Self {
        let _ = value;
        Self(Vec::new())
    }
}
impl From<Vec<Value>> for Values {
    fn from(value: Vec<Value>) -> Self {
        Self(value)
    }
}
impl<const I: usize> From<[Value; I]> for Values {
    fn from(value: [Value; I]) -> Self {
        Self(value.into())
    }
}
impl<const I: usize> From<[RegID; I]> for Values {
    fn from(value: [RegID; I]) -> Self {
        let values = value.into_iter().map(|v| v.into()).collect();
        Self(values)
    }
}
impl From<&[Value]> for Values {
    fn from(value: &[Value]) -> Self {
        Self(value.into())
    }
}
impl From<Vec<RegID>> for Values {
    fn from(value: Vec<RegID>) -> Self {
        let values = value.into_iter().map(|v| Value::Reg(v)).collect();
        Self(values)
    }
}
impl From<&[RegID]> for Values {
    fn from(value: &[RegID]) -> Self {
        let values = value.into_iter().map(|&v| Value::Reg(v)).collect();
        Self(values)
    }
}

pub struct BranchTarget {
    block: BlockID,
    args: Values,
}
impl From<BlockID> for BranchTarget {
    fn from(value: BlockID) -> Self {
        Self {
            block: value,
            args: Values(Vec::new()),
        }
    }
}
impl<T: Into<Values>> From<(BlockID, T)> for BranchTarget {
    fn from(value: (BlockID, T)) -> Self {
        Self {
            block: value.0,
            args: value.1.into(),
        }
    }
}
