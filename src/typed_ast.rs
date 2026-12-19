use crate::ast::{BinaryOp, Linkage, MemberAccessKind, Type, UnaryOp};
use crate::source::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedProgram {
    pub declarations: Vec<TypedExternalDecl>,
    pub eof_span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedExternalDecl {
    Function(TypedFunction),
    Typedef,
    Global(TypedGlobalDecl),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedFunction {
    pub return_type: Type,
    pub name: String,
    pub name_span: Span,
    pub params: Vec<TypedParam>,
    pub body: Vec<TypedStatement>,
    pub linkage: Linkage,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedGlobalDecl {
    pub id: GlobalId,
    pub ty: Type,
    pub name: String,
    pub name_span: Span,
    pub init: Option<TypedInitializer>,
    pub linkage: Linkage,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedParam {
    pub id: LocalId,
    pub ty: Type,
    pub name: String,
    pub name_span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedLocalDecl {
    pub id: LocalId,
    pub ty: Type,
    pub name: String,
    pub name_span: Span,
    pub init: Option<TypedInitializer>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedStatement {
    Decl(Vec<TypedLocalDecl>),
    Return(Option<TypedExpr>),
    Block(Vec<Self>),
    If {
        cond: TypedExpr,
        then_branch: Box<Self>,
        else_branch: Option<Box<Self>>,
    },
    While {
        cond: TypedExpr,
        body: Box<Self>,
    },
    DoWhile {
        body: Box<Self>,
        cond: TypedExpr,
    },
    ExprStatement(TypedExpr),
    Empty,
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    For {
        init: Option<Box<Self>>, // VarDecl, Assign, ExprStatement, Empty
        cond: Option<TypedExpr>,
        post: Option<TypedExpr>,
        body: Box<Self>,
    },
    Switch {
        cond: TypedExpr,
        body: Box<Self>,
        span: Span,
    },
    Case {
        value: i64,
        body: Box<Self>,
        span: Span,
    },
    Default {
        body: Box<Self>,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedInitializer {
    Expr(TypedExpr),
    List(Vec<TypedExpr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedExpr {
    pub kind: TypedExprKind,
    pub ty: Type,
}

impl TypedExpr {
    #[must_use]
    pub const fn diagnostic_span(&self) -> Span {
        match &self.kind {
            TypedExprKind::IntLiteral { span, .. }
            | TypedExprKind::Variable { span, .. }
            | TypedExprKind::Index { span, .. }
            | TypedExprKind::Cast { span, .. }
            | TypedExprKind::Call { span, .. }
            | TypedExprKind::FunctionToPointer { span, .. }
            | TypedExprKind::ArrayToPointer { span, .. }
            | TypedExprKind::LvalueToRvalue { span, .. }
            | TypedExprKind::StringLiteral { span, .. }
            | TypedExprKind::Conditional { span, .. } => *span,
            TypedExprKind::Unary { op_span, .. }
            | TypedExprKind::Binary { op_span, .. }
            | TypedExprKind::Assign { op_span, .. }
            | TypedExprKind::CompoundAssign { op_span, .. }
            | TypedExprKind::PrefixInc { op_span, .. }
            | TypedExprKind::PrefixDec { op_span, .. }
            | TypedExprKind::PostfixInc { op_span, .. }
            | TypedExprKind::PostfixDec { op_span, .. }
            | TypedExprKind::Member { op_span, .. } => *op_span,
            TypedExprKind::FunctionDesignator { name_span, .. } => *name_span,
        }
    }

    #[must_use]
    pub fn is_null_pointer_constant(&self) -> bool {
        self.ty.is_integer() && self.eval_int_constant_expr() == Ok(0)
    }

    pub fn eval_int_constant_expr(&self) -> Result<i64, ConstEvalError> {
        match &self.kind {
            TypedExprKind::IntLiteral { value, .. } => Ok((*value).cast_signed()),
            TypedExprKind::Binary {
                op,
                left,
                right,
                operand_ty,
                ..
            } => {
                let l = left.eval_int_constant_expr()?;
                if matches!(op, BinaryOp::LogicalAnd) && l == 0 {
                    return Ok(0);
                }
                if matches!(op, BinaryOp::LogicalOr) && l != 0 {
                    return Ok(1);
                }
                let r = right.eval_int_constant_expr()?;
                macro_rules! binop {
                            ($ty:ty, $op:ident) => {
                                Ok(i64::from((l as $ty).$op(r as $ty)))
                            };
                            ($ty:ty, $op:ident ?) => {
                                Ok(i64::from((l as $ty).$op(r as $ty).ok_or(ConstEvalError { kind: ConstEvalErrorKind::Overflow, span: self.diagnostic_span()})?))
                            };
                            ($ty:ty, $op:tt) => {
                                Ok(i64::from((l as $ty) $op (r as $ty)))
                            }
                        }
                match (op, operand_ty.is_unsigned_integer()) {
                    (BinaryOp::Add, true) => binop!(u32, wrapping_add),
                    (BinaryOp::Add, false) => binop!(i32, checked_add?),
                    (BinaryOp::Subtract, true) => binop!(u32, wrapping_sub),
                    (BinaryOp::Subtract, false) => binop!(i32, checked_sub?),
                    (BinaryOp::Multiply, true) => binop!(u32, wrapping_mul),
                    (BinaryOp::Multiply, false) => binop!(i32, checked_mul?),
                    (BinaryOp::Divide, _) if r == 0 => Err(ConstEvalError {
                        kind: ConstEvalErrorKind::DivisionByZero,
                        span: self.diagnostic_span(),
                    }),
                    (BinaryOp::Divide, true) => binop!(u32, checked_div?),
                    (BinaryOp::Divide, false) => binop!(i32, checked_div?),
                    (BinaryOp::Remainder, _) if r == 0 => Err(ConstEvalError {
                        kind: ConstEvalErrorKind::RemainderByZero,
                        span: self.diagnostic_span(),
                    }),
                    (BinaryOp::Remainder, true) => binop!(u32, checked_rem?),
                    (BinaryOp::Remainder, false) => binop!(i32, checked_rem?),
                    (BinaryOp::BitAnd, true) => binop!(u32, &),
                    (BinaryOp::BitAnd, false) => binop!(i32, &),
                    (BinaryOp::BitOr, true) => binop!(u32, |),
                    (BinaryOp::BitOr, false) => binop!(i32, |),
                    (BinaryOp::BitXor, true) => binop!(u32, ^),
                    (BinaryOp::BitXor, false) => binop!(i32, ^),
                    (BinaryOp::Equal, _) => Ok(i64::from(l as u32 == r as u32)),
                    (BinaryOp::NotEqual, _) => Ok(i64::from(l as u32 != r as u32)),
                    (BinaryOp::Greater, true) => Ok(i64::from(l as u32 > r as u32)),
                    (BinaryOp::Greater, false) => Ok(i64::from(l as i32 > r as i32)),
                    (BinaryOp::GreaterEqual, true) => Ok(i64::from(l as u32 >= r as u32)),
                    (BinaryOp::GreaterEqual, false) => Ok(i64::from(l as i32 >= r as i32)),
                    (BinaryOp::Less, true) => Ok(i64::from((l as u32) < r as u32)),
                    (BinaryOp::Less, false) => Ok(i64::from((l as i32) < r as i32)),
                    (BinaryOp::LessEqual, true) => Ok(i64::from(l as u32 <= r as u32)),
                    (BinaryOp::LessEqual, false) => Ok(i64::from(l as i32 <= r as i32)),
                    (BinaryOp::LogicalAnd, _) => Ok(i64::from(l != 0 && r != 0)),
                    (BinaryOp::LogicalOr, _) => Ok(i64::from(l != 0 || r != 0)),
                    (BinaryOp::ShiftLeft, true) if (0..32).contains(&r) => binop!(u32, <<),
                    (BinaryOp::ShiftLeft, false) if (0..32).contains(&r) && (l >= 0) => {
                        Ok(i64::from(i32::try_from(l << r).map_err(|_| {
                            ConstEvalError {
                                kind: ConstEvalErrorKind::Overflow,
                                span: self.diagnostic_span(),
                            }
                        })?))
                    }
                    (BinaryOp::ShiftRight, true) if (0..32).contains(&r) => binop!(u32, >>),
                    (BinaryOp::ShiftRight, false) if (0..32).contains(&r) => binop!(i32, >>),
                    (BinaryOp::ShiftLeft | BinaryOp::ShiftRight, _) => Err(ConstEvalError {
                        kind: ConstEvalErrorKind::InvalidShift,
                        span: self.diagnostic_span(),
                    }),
                }
            }
            TypedExprKind::Conditional {
                condition,
                true_expr,
                false_expr,
                ..
            } => {
                if condition.eval_int_constant_expr()? != 0 {
                    true_expr.eval_int_constant_expr()
                } else {
                    false_expr.eval_int_constant_expr()
                }
            }
            TypedExprKind::Unary { op, expr, .. } => {
                let v = expr.eval_int_constant_expr()?;
                match op {
                    UnaryOp::Negate => {
                        if self.ty.is_unsigned_integer() {
                            Ok(i64::from((v as u32).wrapping_neg()))
                        } else {
                            Ok(i64::from((v as i32).checked_neg().ok_or(
                                ConstEvalError {
                                    kind: ConstEvalErrorKind::Overflow,
                                    span: self.diagnostic_span(),
                                },
                            )?))
                        }
                    }
                    _ => Err(ConstEvalError {
                        kind: ConstEvalErrorKind::NotConstant,
                        span: self.diagnostic_span(),
                    }),
                }
            }
            _ => Err(ConstEvalError {
                kind: ConstEvalErrorKind::NotConstant,
                span: self.diagnostic_span(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedExprKind {
    IntLiteral {
        value: u64,
        span: Span,
    },
    Variable {
        id: ObjectId,
        name: String,
        span: Span,
    },
    Binary {
        op: BinaryOp,
        op_span: Span,
        operand_ty: Type,
        left: Box<TypedExpr>,
        right: Box<TypedExpr>,
    },
    Unary {
        op: UnaryOp,
        op_span: Span,
        expr: Box<TypedExpr>,
    },
    Call {
        callee: Box<TypedExpr>,
        args: Vec<TypedExpr>,
        span: Span,
    },
    Assign {
        target: Box<TypedExpr>,
        op_span: Span,
        value: Box<TypedExpr>,
    },
    CompoundAssign {
        target: Box<TypedExpr>,
        op: BinaryOp,
        op_span: Span,
        operand_ty: Type,
        value: Box<TypedExpr>,
    },
    PrefixInc {
        expr: Box<TypedExpr>,
        op_span: Span,
    },
    PrefixDec {
        expr: Box<TypedExpr>,
        op_span: Span,
    },
    PostfixInc {
        expr: Box<TypedExpr>,
        op_span: Span,
    },
    PostfixDec {
        expr: Box<TypedExpr>,
        op_span: Span,
    },
    Index {
        base: Box<TypedExpr>,
        index: Box<TypedExpr>,
        span: Span,
    },
    Cast {
        target_ty: Type,
        expr: Box<TypedExpr>,
        span: Span,
    },
    FunctionDesignator {
        name: String,
        name_span: Span,
    },
    FunctionToPointer {
        expr: Box<TypedExpr>,
        span: Span,
    },
    ArrayToPointer {
        expr: Box<TypedExpr>,
        span: Span,
    },
    LvalueToRvalue {
        expr: Box<TypedExpr>,
        span: Span,
    },
    StringLiteral {
        bytes: Vec<u8>,
        span: Span,
    },
    Member {
        base: Box<TypedExpr>,
        access: MemberAccessKind,
        field: String,
        field_span: Span,
        op_span: Span,
        offset: usize,
    },
    Conditional {
        condition: Box<TypedExpr>,
        true_expr: Box<TypedExpr>,
        false_expr: Box<TypedExpr>,
        span: Span,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LocalId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlobalId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectId {
    Local(LocalId),
    Global(GlobalId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstEvalErrorKind {
    NotConstant,
    DivisionByZero,
    RemainderByZero,
    Overflow,
    InvalidShift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConstEvalError {
    pub kind: ConstEvalErrorKind,
    pub span: Span,
}
