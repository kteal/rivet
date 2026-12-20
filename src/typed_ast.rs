use crate::ast::{BinaryOp, Linkage, MemberAccessKind, UnaryOp};
use crate::source::Span;
use crate::types::Type;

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
        self.ty.is_integer() && self.eval_integer_constant_expr() == Ok(0)
    }

    fn eval_binary_constant_expr(
        &self,
        op: BinaryOp,
        left: &Self,
        right: &Self,
        operand_ty: &Type,
    ) -> Result<i64, ConstEvalError> {
        let l = left.eval_integer_constant_expr()?;
        if matches!(op, BinaryOp::LogicalAnd) && l == 0 {
            return Ok(0);
        }
        if matches!(op, BinaryOp::LogicalOr) && l != 0 {
            return Ok(1);
        }
        let r = right.eval_integer_constant_expr()?;
        macro_rules! binop {
                            ($convert:ident, $op:ident) => {
                                Ok(i64::from(($convert(l)).$op($convert(r))))
                            };
                            ($convert:ident, $op:ident ?) => {
                                Ok(i64::from(($convert(l)).$op($convert(r)).ok_or(ConstEvalError { kind: ConstEvalErrorKind::Overflow, span: self.diagnostic_span()})?))
                            };
                            ($convert:ident, $op:tt) => {
                                Ok(i64::from(($convert(l)) $op ($convert(r))))
                            }
                        }
        match (op, operand_ty.is_unsigned_integer()) {
            (BinaryOp::Add, true) => binop!(as_u32, wrapping_add),
            (BinaryOp::Add, false) => binop!(as_i32, checked_add?),
            (BinaryOp::Subtract, true) => binop!(as_u32, wrapping_sub),
            (BinaryOp::Subtract, false) => binop!(as_i32, checked_sub?),
            (BinaryOp::Multiply, true) => binop!(as_u32, wrapping_mul),
            (BinaryOp::Multiply, false) => binop!(as_i32, checked_mul?),
            (BinaryOp::Divide, _) if r == 0 => Err(ConstEvalError {
                kind: ConstEvalErrorKind::DivisionByZero,
                span: self.diagnostic_span(),
            }),
            (BinaryOp::Divide, true) => binop!(as_u32, checked_div?),
            (BinaryOp::Divide, false) => binop!(as_i32, checked_div?),
            (BinaryOp::Remainder, _) if r == 0 => Err(ConstEvalError {
                kind: ConstEvalErrorKind::RemainderByZero,
                span: self.diagnostic_span(),
            }),
            (BinaryOp::Remainder, true) => binop!(as_u32, checked_rem?),
            (BinaryOp::Remainder, false) => binop!(as_i32, checked_rem?),
            (BinaryOp::BitAnd, true) => binop!(as_u32, &),
            (BinaryOp::BitAnd, false) => binop!(as_i32, &),
            (BinaryOp::BitOr, true) => binop!(as_u32, |),
            (BinaryOp::BitOr, false) => binop!(as_i32, |),
            (BinaryOp::BitXor, true) => binop!(as_u32, ^),
            (BinaryOp::BitXor, false) => binop!(as_i32, ^),
            (BinaryOp::Equal, _) => Ok(i64::from(as_u32(l) == as_u32(r))),
            (BinaryOp::NotEqual, _) => Ok(i64::from(as_u32(l) != as_u32(r))),
            (BinaryOp::Greater, true) => Ok(i64::from(as_u32(l) > as_u32(r))),
            (BinaryOp::Greater, false) => Ok(i64::from(as_i32(l) > as_i32(r))),
            (BinaryOp::GreaterEqual, true) => Ok(i64::from(as_u32(l) >= as_u32(r))),
            (BinaryOp::GreaterEqual, false) => Ok(i64::from(as_i32(l) >= as_i32(r))),
            (BinaryOp::Less, true) => Ok(i64::from((as_u32(l)) < as_u32(r))),
            (BinaryOp::Less, false) => Ok(i64::from((as_i32(l)) < as_i32(r))),
            (BinaryOp::LessEqual, true) => Ok(i64::from(as_u32(l) <= as_u32(r))),
            (BinaryOp::LessEqual, false) => Ok(i64::from(as_i32(l) <= as_i32(r))),
            (BinaryOp::LogicalAnd, _) => Ok(i64::from(l != 0 && r != 0)),
            (BinaryOp::LogicalOr, _) => Ok(i64::from(l != 0 || r != 0)),
            (BinaryOp::ShiftLeft, true) if (0..32).contains(&r) => binop!(as_u32, <<),
            (BinaryOp::ShiftLeft, false) if (0..32).contains(&r) && (l >= 0) => {
                Ok(i64::from(i32::try_from(l << r).map_err(|_| {
                    ConstEvalError {
                        kind: ConstEvalErrorKind::Overflow,
                        span: self.diagnostic_span(),
                    }
                })?))
            }
            (BinaryOp::ShiftRight, true) if (0..32).contains(&r) => binop!(as_u32, >>),
            (BinaryOp::ShiftRight, false) if (0..32).contains(&r) => binop!(as_i32, >>),
            (BinaryOp::ShiftLeft | BinaryOp::ShiftRight, _) => Err(ConstEvalError {
                kind: ConstEvalErrorKind::InvalidShift,
                span: self.diagnostic_span(),
            }),
        }
    }

    /// Evaluates an integer constant expression using RV32 integer widths.
    /// Logical and conditional operators evaluate only the operands they need.
    ///
    /// # Errors
    ///
    /// Returns a [`ConstEvalError`] at the failing subexpression if it cannot
    /// be evaluated as a constant, overflows, uses an invalid shift, or divides
    /// or takes a remainder by zero.
    pub fn eval_integer_constant_expr(&self) -> Result<i64, ConstEvalError> {
        match &self.kind {
            TypedExprKind::IntLiteral { value, .. } => Ok((*value).cast_signed()),
            TypedExprKind::Binary {
                op,
                left,
                right,
                operand_ty,
                ..
            } => self.eval_binary_constant_expr(*op, left, right, operand_ty),
            TypedExprKind::Conditional {
                condition,
                true_expr,
                false_expr,
                ..
            } => {
                let result = if condition.eval_integer_constant_expr()? != 0 {
                    true_expr.eval_integer_constant_expr()?
                } else {
                    false_expr.eval_integer_constant_expr()?
                };

                if self.ty.is_unsigned_integer() {
                    Ok(i64::from(as_u32(result)))
                } else {
                    Ok(i64::from(as_i32(result)))
                }
            }
            TypedExprKind::Unary { op, expr, .. } => {
                let v = expr.eval_integer_constant_expr()?;
                match op {
                    UnaryOp::Negate => {
                        if self.ty.is_unsigned_integer() {
                            Ok(i64::from((as_u32(v)).wrapping_neg()))
                        } else {
                            Ok(i64::from((as_i32(v)).checked_neg().ok_or_else(|| {
                                ConstEvalError {
                                    kind: ConstEvalErrorKind::Overflow,
                                    span: self.diagnostic_span(),
                                }
                            })?))
                        }
                    }
                    _ => Err(ConstEvalError {
                        kind: ConstEvalErrorKind::NotConstant,
                        span: self.diagnostic_span(),
                    }),
                }
            }
            TypedExprKind::Cast {
                target_ty, expr, ..
            } => {
                if !expr.ty.is_integer() {
                    return Err(ConstEvalError {
                        kind: ConstEvalErrorKind::NotConstant,
                        span: self.diagnostic_span(),
                    });
                }

                if let Some(properties) = target_ty.integer_properties() {
                    Ok(properties.convert_value(expr.eval_integer_constant_expr()?))
                } else {
                    Err(ConstEvalError {
                        kind: ConstEvalErrorKind::NotConstant,
                        span: self.diagnostic_span(),
                    })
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

#[allow(clippy::cast_possible_truncation)]
#[must_use]
const fn as_i32(x: i64) -> i32 {
    x as i32
}

#[allow(clippy::cast_possible_truncation)]
#[allow(clippy::cast_sign_loss)]
#[must_use]
const fn as_u32(x: i64) -> u32 {
    x as u32
}
