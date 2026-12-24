//! Integer constant expressions. (Sprint 00-15, EXPR-14)
//!
//! [`Analysis::eval_constant`] computes the value of an expression that `analyze` has typed. Operands are
//! integer and character constants, `sizeof`, and casts to integer types (ISO C17 6.6p6). Assignment,
//! `++`/`--`, calls and the comma operator are never constant, not even in an operand that is not
//! evaluated (6.6p3 would allow that).
//!
//! Undefined behaviour is an error here (docs/c-subset.md, section 3), but only in operands that are
//! evaluated: `1 || 1 / 0` is 1.

use yek_ast::{BinaryOp, Expr, ExprKind, UnaryOp};
use yek_diagnostics::Span;

use crate::resolve::Analysis;
use crate::types::{IntType, Type};

/// Why an expression has no constant value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConstError {
    /// The reason.
    pub kind: ConstErrorKind,
    /// The operand or operation at fault.
    pub span: Span,
}

/// The reason in a [`ConstError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstErrorKind {
    /// Not a constant expression, or one with a type error.
    NotConstant,
    /// The result does not fit its signed type.
    Overflow,
    /// `/` or `%` by zero.
    DivisionByZero,
    /// Negative shift count, or one not less than the width of the left operand.
    ShiftCount,
}

impl Analysis {
    /// The value of `e`, which must belong to the analyzed file. It is a value of the type of `e`.
    pub fn eval_constant(&self, e: &Expr) -> Result<i128, ConstError> {
        if let Some(span) = self.non_constant(e) {
            return Err(ConstError {
                kind: ConstErrorKind::NotConstant,
                span,
            });
        }
        self.eval(e)
    }

    /// The first part of `e` that cannot appear in a constant expression.
    fn non_constant(&self, e: &Expr) -> Option<Span> {
        if self.int_type(e.span).is_none() {
            return Some(e.span);
        }
        match &e.kind {
            ExprKind::IntLit(_) | ExprKind::CharLit(_) | ExprKind::SizeofType(_) => None,
            // the operand is not evaluated
            ExprKind::SizeofExpr(_) => None,
            ExprKind::Paren(x) | ExprKind::Cast { operand: x, .. } => self.non_constant(x),
            ExprKind::Unary {
                op: UnaryOp::Plus | UnaryOp::Neg | UnaryOp::Not | UnaryOp::BitNot,
                operand,
            } => self.non_constant(operand),
            ExprKind::Binary { .. } => {
                let (first, rest) = left_chain(e, |_| true);
                self.non_constant(first)
                    .or_else(|| rest.iter().find_map(|(_, _, rhs)| self.non_constant(rhs)))
            }
            ExprKind::Conditional {
                cond,
                then,
                otherwise,
            } => [cond, then, otherwise]
                .into_iter()
                .find_map(|x| self.non_constant(x)),
            _ => Some(e.span),
        }
    }

    fn int_type(&self, span: Span) -> Option<IntType> {
        match self.types.get(self.expr_type(span)?) {
            Type::Int(t) => Some(*t),
            _ => None,
        }
    }

    /// The type of an operand that [`Self::non_constant`] accepted.
    fn known_type(&self, span: Span) -> IntType {
        self.int_type(span).expect("checked by non_constant")
    }

    fn eval(&self, e: &Expr) -> Result<i128, ConstError> {
        let ty = self.known_type(e.span);
        match &e.kind {
            ExprKind::IntLit(lit) => Ok(lit.value.into()),
            ExprKind::CharLit(c) => Ok((*c).into()),
            ExprKind::Paren(x) => self.eval(x),
            ExprKind::Cast { operand, .. } => Ok(ty.convert(self.eval(operand)?, self.model)),
            ExprKind::SizeofExpr(x) => self.size_at(x.span),
            ExprKind::SizeofType(t) => self.size_at(t.span),
            ExprKind::Unary { op, operand } => {
                let v = self.eval(operand)?;
                match op {
                    UnaryOp::Not => Ok(i128::from(v == 0)),
                    UnaryOp::Neg => self.fit(-v, ty, e.span),
                    UnaryOp::BitNot => Ok(ty.convert(!v, self.model)),
                    _ => Ok(v),
                }
            }
            ExprKind::Binary {
                op: op @ (BinaryOp::LogAnd | BinaryOp::LogOr),
                lhs,
                rhs,
            } => {
                let left = self.eval(lhs)? != 0;
                // the left operand alone may decide the result
                let value = match op {
                    BinaryOp::LogAnd => left && self.eval(rhs)? != 0,
                    _ => left || self.eval(rhs)? != 0,
                };
                Ok(value.into())
            }
            ExprKind::Binary { .. } => {
                let logical = |op| matches!(op, BinaryOp::LogAnd | BinaryOp::LogOr);
                let (first, rest) = left_chain(e, |op| !logical(op));
                let mut value = self.eval(first)?;
                let mut left = first;
                for (node, op, rhs) in rest {
                    let types = (self.known_type(left.span), self.known_type(rhs.span));
                    value = self.binary(op, (value, self.eval(rhs)?), types, node.span)?;
                    left = node;
                }
                Ok(value)
            }
            ExprKind::Conditional {
                cond,
                then,
                otherwise,
            } => {
                let chosen = if self.eval(cond)? != 0 {
                    then
                } else {
                    otherwise
                };
                Ok(ty.convert(self.eval(chosen)?, self.model))
            }
            _ => unreachable!("rejected by non_constant"),
        }
    }

    /// `sizeof` of the operand or type name at `span`.
    fn size_at(&self, span: Span) -> Result<i128, ConstError> {
        self.expr_type(span)
            .and_then(|ty| self.types.size_of(ty, self.model))
            .map(i128::from)
            .ok_or(ConstError {
                kind: ConstErrorKind::NotConstant,
                span,
            })
    }

    /// `value` as the result of an operation of type `ty`: unsigned types wrap, signed types overflow.
    fn fit(&self, value: i128, ty: IntType, span: Span) -> Result<i128, ConstError> {
        let converted = ty.convert(value, self.model);
        if ty.is_signed() && converted != value {
            return Err(ConstError {
                kind: ConstErrorKind::Overflow,
                span,
            });
        }
        Ok(converted)
    }

    /// Applies any binary operator but `&&` and `||`.
    fn binary(
        &self,
        op: BinaryOp,
        (a, b): (i128, i128),
        (a_ty, b_ty): (IntType, IntType),
        span: Span,
    ) -> Result<i128, ConstError> {
        let fail = |kind| Err(ConstError { kind, span });
        if matches!(op, BinaryOp::Shl | BinaryOp::Shr) {
            let ty = a_ty.promoted();
            if b < 0 || b >= i128::from(8 * ty.size(self.model)) {
                return fail(ConstErrorKind::ShiftCount);
            }
            return match op {
                // shifting a negative value to the left is undefined (ISO C17 6.5.7p4)
                BinaryOp::Shl if a < 0 => fail(ConstErrorKind::Overflow),
                BinaryOp::Shl => self.fit(a << b, ty, span),
                _ => Ok(a >> b),
            };
        }
        let ty = a_ty.common(b_ty, self.model);
        let (a, b) = (ty.convert(a, self.model), ty.convert(b, self.model));
        let value = match op {
            // the product of two 64-bit unsigned values may not fit in 128 signed bits, but its low bits,
            // the only ones that matter then, are still right
            BinaryOp::Mul => a.wrapping_mul(b),
            BinaryOp::Div | BinaryOp::Rem if b == 0 => return fail(ConstErrorKind::DivisionByZero),
            BinaryOp::Div => a / b,
            BinaryOp::Rem => {
                // `INT_MIN % -1` is undefined because the quotient does not fit
                self.fit(a / b, ty, span)?;
                a % b
            }
            BinaryOp::Add => a + b,
            BinaryOp::Sub => a - b,
            BinaryOp::BitAnd => a & b,
            BinaryOp::BitXor => a ^ b,
            BinaryOp::BitOr => a | b,
            BinaryOp::Lt => return Ok((a < b).into()),
            BinaryOp::Gt => return Ok((a > b).into()),
            BinaryOp::Le => return Ok((a <= b).into()),
            BinaryOp::Ge => return Ok((a >= b).into()),
            BinaryOp::Eq => return Ok((a == b).into()),
            BinaryOp::Ne => return Ok((a != b).into()),
            BinaryOp::Shl | BinaryOp::Shr | BinaryOp::LogAnd | BinaryOp::LogOr => {
                unreachable!("handled above or by the caller")
            }
        };
        self.fit(value, ty, span)
    }
}

/// One step of a [`left_chain`]: the whole node, its operator and its right operand.
pub(crate) type ChainStep<'a> = (&'a Expr, BinaryOp, &'a Expr);

/// Splits `a + b - c`, which nests to the left, into `a` and the steps `(a + b, +, b)`, `(a + b - c, -, c)`,
/// so that long chains are processed by a loop. The chain stops at an operator that `accept` refuses.
pub(crate) fn left_chain(
    e: &Expr,
    accept: impl Fn(BinaryOp) -> bool,
) -> (&Expr, Vec<ChainStep<'_>>) {
    let mut steps = Vec::new();
    let mut first = e;
    while let ExprKind::Binary { op, lhs, rhs } = &first.kind {
        if !accept(*op) {
            break;
        }
        steps.push((first, *op, &**rhs));
        first = lhs;
    }
    steps.reverse();
    (first, steps)
}
