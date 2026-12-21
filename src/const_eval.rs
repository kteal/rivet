use crate::ast::{BinaryOp, UnaryOp};
use crate::source::Span;
use crate::typed_ast::{TypedExpr, TypedExprKind};
use crate::types::Type;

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

impl TypedExpr {
    fn eval_binary_constant_expr(
        &self,
        op: BinaryOp,
        left: &Self,
        right: &Self,
        operand_ty: &Type,
    ) -> Result<i64, ConstEvalError> {
        if matches!(op, BinaryOp::Comma) {
            return Err(ConstEvalError {
                kind: ConstEvalErrorKind::NotConstant,
                span: self.diagnostic_span(),
            });
        }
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
            (BinaryOp::Comma, _) => unreachable!("handled above"),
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
                    UnaryOp::LogicalNot => Ok(i64::from(v == 0)),
                    UnaryOp::BitwiseNot => self.ty.integer_properties().map_or_else(
                        || {
                            Err(ConstEvalError {
                                kind: ConstEvalErrorKind::NotConstant,
                                span: self.diagnostic_span(),
                            })
                        },
                        |properties| Ok(properties.convert_value(!v)),
                    ),
                    _ => Err(ConstEvalError {
                        kind: ConstEvalErrorKind::NotConstant,
                        span: self.diagnostic_span(),
                    }),
                }
            }
            TypedExprKind::Cast { expr, .. } => {
                if !expr.ty.is_integer() {
                    return Err(ConstEvalError {
                        kind: ConstEvalErrorKind::NotConstant,
                        span: self.diagnostic_span(),
                    });
                }

                if let Some(properties) = self.ty.integer_properties() {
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

    pub(crate) fn eval_global_initializer(&self) -> Result<i64, ConstEvalError> {
        if self.ty.is_pointer()
            && let TypedExprKind::Cast { expr, .. } = &self.kind
            && expr.is_null_pointer_constant()
        {
            Ok(0)
        } else {
            self.eval_integer_constant_expr()
        }
    }
}
