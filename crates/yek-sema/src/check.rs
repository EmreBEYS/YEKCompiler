//! Type checking of expressions (Sprint 00-15, EXPR-10 and EXPR-11) and the rules for functions
//! (Sprint 00-16).
//!
//! Runs after [`crate::resolve`] and records the type of every expression in
//! [`Analysis::expr_types`]. Implicit conversions are not recorded: they follow from the types of the
//! operands ([`IntType::promoted`], [`IntType::common`]).
//!
//! An operand whose value is used must have an integer type. A function name is a value only as a
//! function pointer, which the subset does not have, so it may only be called (or ignored).
//!
//! An expression that contains an error has no type, and nothing more is reported about the expressions
//! around it.
//!
//! Errors: `E0305` invalid type name, `E0310` modification of a `const` object, `E0311` modification of
//! something that is not an object, `E0312` integer constant without a type, `E0313` `void` used as a
//! value, `E0314` function used as a value, `E0315` call of something that is not a function, `E0316`
//! wrong number of arguments, `E0317` `sizeof` of `void` or a function, `E0318` file-scope initializer
//! that is not constant, `E0319` undefined behaviour in a constant expression, `E0320` string literal.
//!
//! Functions: `E0321` value returned from a `void` function, `E0322` `return` without a value in any other
//! function, `E0323` `break` or `continue` outside a loop, `E0324` unnamed parameter in a definition,
//! `E0325` wrong type of `main`. Reaching the `}` of a function that returns a value is not an error: it is
//! undefined only if the caller uses the value (ISO C17 6.9.1p12), and `main` then returns 0.

use yek_ast::{
    BinaryOp, Block, BlockItem, Declaration, Expr, ExprKind, ExternalDecl, ForInit, FunctionDef,
    Ident, InitializerKind, Stmt, StmtKind, TranslationUnit, TypeName, UnaryOp,
};
use yek_diagnostics::{Diagnostic, Span};

use crate::consteval::{left_chain, ConstError, ConstErrorKind};
use crate::resolve::Analysis;
use crate::symbol::{Namespace, ScopeId, Symbol, SymbolId, SymbolKind};
use crate::types::{int_literal_type, specs_type, IntType, Type, TypeId};

/// Types and checks every expression of `unit`.
pub(crate) fn check(unit: &TranslationUnit, analysis: &mut Analysis) {
    let mut c = Checker {
        a: analysis,
        function: None,
        loops: 0,
    };
    for item in &unit.items {
        match item {
            ExternalDecl::Function(f) => c.function(f),
            ExternalDecl::Declaration(d) => c.declaration(d, true),
        }
    }
    c.main_type();
}

struct Checker<'a> {
    a: &'a mut Analysis,
    /// The function whose body is being checked.
    function: Option<Function<'a>>,
    /// Number of loops around the current statement.
    loops: usize,
}

/// What a `return` statement needs to know about its function.
#[derive(Clone)]
struct Function<'a> {
    name: &'a Ident,
    /// The return type spelled by this definition, even if another declaration disagrees with it.
    /// `None` if it is invalid.
    ret: Option<Type>,
}

impl<'a> Checker<'a> {
    // ---- functions --------------------------------------------------------------------------------

    fn function(&mut self, f: &'a FunctionDef) {
        let name = &f.declarator.name;
        if let Some(list) = f.params().filter(|p| !p.is_void()) {
            for p in list.params.iter().filter(|p| p.declarator.is_none()) {
                // a `void` parameter is already an error, and a name would not help
                if !matches!(specs_type(&p.specs), Ok(Some(Type::Void))) {
                    self.a.diagnostics.push(unnamed_parameter(name, p.span));
                }
            }
        }
        self.function = Some(Function {
            name,
            // an invalid type was reported when the function was declared
            ret: specs_type(&f.specs).ok().flatten(),
        });
        self.block(&f.body);
        self.function = None;
    }

    /// `return;` or `return e;` (ISO C17 6.8.6.4p1).
    fn return_stmt(&mut self, value: &Option<Expr>, span: Span) {
        let function = self.function.clone().expect("inside a function body");
        match (value, function.ret) {
            // even an expression of type `void` is not allowed here
            (Some(e), Some(Type::Void)) => {
                if self.expr(e).is_some() {
                    let d = value_from_void(function.name, e.span);
                    self.a.diagnostics.push(d);
                }
            }
            (Some(e), Some(_)) => {
                self.value(e);
            }
            (None, Some(Type::Int(t))) => {
                let d = missing_value(function.name, t, span);
                self.a.diagnostics.push(d);
            }
            // the return type is invalid, or `return;` in a `void` function
            _ => self.optional(value),
        }
    }

    /// `break;` or `continue;` (ISO C17 6.8.6.2p1, 6.8.6.3p1; the subset has no `switch`).
    fn jump(&mut self, what: &str, span: Span) {
        if self.loops == 0 {
            self.a.diagnostics.push(outside_loop(what, span));
        }
    }

    fn loop_body(&mut self, body: &Stmt) {
        self.loops += 1;
        self.stmt(body);
        self.loops -= 1;
    }

    /// `main` is `int main(void)` (ISO C17 5.1.2.2.1; the form with `argv` needs pointers).
    fn main_type(&mut self) {
        let symbols = &self.a.symbols;
        let Some(id) = symbols.lookup_in(ScopeId::FILE, "main", Namespace::Ordinary) else {
            return;
        };
        let Some(ty) = self.a.type_of(id) else { return };
        let Type::Function(f) = self.a.types.get(ty.ty) else {
            return;
        };
        let returns_int = *self.a.types.get(f.ret) == Type::Int(IntType::Int);
        let has_params = !f.params.is_empty() || f.variadic;
        if !returns_int || has_params {
            let at = symbols.symbol(id).first_declaration();
            let d = wrong_main(at, &self.a.types.display(ty), has_params);
            self.a.diagnostics.push(d);
        }
    }

    // ---- declarations and statements --------------------------------------------------------------

    fn declaration(&mut self, d: &Declaration, file_scope: bool) {
        for init in &d.declarators {
            let Some(InitializerKind::Expr(e)) = init.init.as_ref().map(|i| &i.kind) else {
                continue;
            };
            let declared = self.a.symbol_at(init.declarator.name.span);
            if declared.is_some_and(|id| self.a.symbols.symbol(id).kind == SymbolKind::Function) {
                self.expr(e); // the initializer itself was reported as E0307
            } else if self.value(e).is_some() && file_scope {
                // an object with static storage duration (ISO C17 6.7.9p4)
                if let Err(error) = self.a.eval_constant(e) {
                    self.a.diagnostics.push(bad_constant(error));
                }
            }
        }
    }

    fn block(&mut self, b: &Block) {
        for item in &b.items {
            match item {
                BlockItem::Decl(d) => self.declaration(d, false),
                BlockItem::Stmt(s) => self.stmt(s),
            }
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Compound(b) => self.block(b),
            StmtKind::Expr(e) => self.optional(e),
            StmtKind::Return(e) => self.return_stmt(e, s.span),
            StmtKind::If {
                cond,
                then,
                otherwise,
            } => {
                self.value(cond);
                self.stmt(then);
                if let Some(o) = otherwise {
                    self.stmt(o);
                }
            }
            StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
                self.value(cond);
                self.loop_body(body);
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                match init {
                    ForInit::Decl(d) => self.declaration(d, false),
                    ForInit::Expr(e) => self.optional(e),
                }
                if let Some(e) = cond {
                    self.value(e);
                }
                self.optional(step);
                self.loop_body(body);
            }
            StmtKind::Continue => self.jump("continue", s.span),
            StmtKind::Break => self.jump("break", s.span),
        }
    }

    /// An expression whose value is not used.
    fn optional(&mut self, e: &Option<Expr>) {
        if let Some(e) = e {
            self.expr(e);
        }
    }

    // ---- expressions ------------------------------------------------------------------------------

    fn int(&mut self, t: IntType) -> TypeId {
        self.a.types.intern(Type::Int(t))
    }

    /// Types `e` and records the result.
    fn expr(&mut self, e: &Expr) -> Option<TypeId> {
        let ty = self.compute(e)?;
        self.a.expr_types.insert(e.span, ty);
        Some(ty)
    }

    /// Types `e`, whose value is used, so that it must be an integer.
    fn value(&mut self, e: &Expr) -> Option<IntType> {
        let ty = self.expr(e)?;
        self.as_value(e.span, ty)
    }

    fn as_value(&mut self, span: Span, ty: TypeId) -> Option<IntType> {
        let d = match self.a.types.get(ty) {
            Type::Int(t) => return Some(*t),
            Type::Void => void_value(span),
            Type::Function(_) => function_value(span),
        };
        self.a.diagnostics.push(d);
        None
    }

    fn compute(&mut self, e: &Expr) -> Option<TypeId> {
        match &e.kind {
            ExprKind::Ident(_) => {
                let id = self.a.symbol_at(e.span)?;
                Some(self.a.type_of(id)?.ty)
            }
            ExprKind::IntLit(lit) => match int_literal_type(lit, self.a.model) {
                Some(t) => Some(self.int(t)),
                None => {
                    self.a.diagnostics.push(huge_constant(e.span));
                    None
                }
            },
            // a character constant has type `int` (ISO C17 6.4.4.4p10)
            ExprKind::CharLit(_) => Some(self.int(IntType::Int)),
            ExprKind::StringLit(_) => {
                self.a.diagnostics.push(string_literal(e.span));
                None
            }
            ExprKind::Paren(x) => self.expr(x),
            ExprKind::Unary { op, operand } => self.unary(*op, operand),
            ExprKind::Binary { .. } => self.binary_chain(e),
            ExprKind::Assign { lhs, rhs, .. } => {
                let target = self.expr(lhs);
                let assignable = self.modifiable(lhs, "assign to");
                self.value(rhs)?;
                // any integer converts to any other; the result has the type of the left side
                assignable.and(target)
            }
            ExprKind::Conditional {
                cond,
                then,
                otherwise,
            } => {
                let cond = self.value(cond);
                let (a, b) = (self.expr(then), self.expr(otherwise));
                let (a, b) = (a?, b?);
                let void = |c: &Self, ty| *c.a.types.get(ty) == Type::Void;
                let ty = if void(self, a) && void(self, b) {
                    a
                } else {
                    let left = self.as_value(then.span, a);
                    let right = self.as_value(otherwise.span, b);
                    let common = left?.common(right?, self.a.model);
                    self.int(common)
                };
                cond.map(|_| ty)
            }
            ExprKind::Comma(items) => {
                let types: Vec<_> = items.iter().map(|x| self.expr(x)).collect();
                types.into_iter().collect::<Option<Vec<_>>>()?.pop()
            }
            ExprKind::Cast { ty, operand } => {
                let target = self.type_name(ty);
                if target.is_some_and(|t| *self.a.types.get(t) == Type::Void) {
                    self.expr(operand)?; // `(void)x` ignores the value
                } else {
                    self.value(operand)?;
                }
                target
            }
            ExprKind::SizeofExpr(x) => {
                let ty = self.expr(x)?;
                self.sizeof(x.span, ty)
            }
            ExprKind::SizeofType(t) => {
                let ty = self.type_name(t)?;
                self.sizeof(t.span, ty)
            }
            ExprKind::Call { callee, args } => self.call(callee, args),
            // rejected by the parser before Sprints 00-28 and 00-29
            ExprKind::Index { .. } | ExprKind::Member { .. } => None,
        }
    }

    fn unary(&mut self, op: UnaryOp, operand: &Expr) -> Option<TypeId> {
        let verb = match op {
            UnaryOp::Not => {
                self.value(operand)?;
                return Some(self.int(IntType::Int));
            }
            UnaryOp::Plus | UnaryOp::Neg | UnaryOp::BitNot => {
                let t = self.value(operand)?.promoted();
                return Some(self.int(t));
            }
            UnaryOp::PreInc | UnaryOp::PostInc => "increment",
            UnaryOp::PreDec | UnaryOp::PostDec => "decrement",
            // rejected by the parser before Sprint 00-28
            UnaryOp::Deref | UnaryOp::AddrOf => return None,
        };
        let ty = self.expr(operand);
        self.modifiable(operand, verb).and(ty)
    }

    /// `a + b - c ...`, by a loop (see [`left_chain`]).
    fn binary_chain(&mut self, e: &Expr) -> Option<TypeId> {
        let (first, steps) = left_chain(e, |_| true);
        let mut left = self.value(first);
        for (node, op, rhs) in steps {
            let right = self.value(rhs);
            left = left.zip(right).map(|(a, b)| self.binary_type(op, a, b));
            if let Some(t) = left {
                let ty = self.int(t);
                self.a.expr_types.insert(node.span, ty);
            }
        }
        left.map(|t| self.int(t))
    }

    /// The result type of a binary operator (ISO C17 6.5.5 to 6.5.14).
    fn binary_type(&self, op: BinaryOp, a: IntType, b: IntType) -> IntType {
        match op {
            BinaryOp::Mul
            | BinaryOp::Div
            | BinaryOp::Rem
            | BinaryOp::Add
            | BinaryOp::Sub
            | BinaryOp::BitAnd
            | BinaryOp::BitXor
            | BinaryOp::BitOr => a.common(b, self.a.model),
            // the operands of a shift are promoted separately
            BinaryOp::Shl | BinaryOp::Shr => a.promoted(),
            BinaryOp::Lt
            | BinaryOp::Gt
            | BinaryOp::Le
            | BinaryOp::Ge
            | BinaryOp::Eq
            | BinaryOp::Ne
            | BinaryOp::LogAnd
            | BinaryOp::LogOr => IntType::Int,
        }
    }

    fn type_name(&mut self, t: &TypeName) -> Option<TypeId> {
        if t.declarator.is_some() {
            return None; // pointers and arrays, rejected by the parser before Sprint 00-28
        }
        match specs_type(&t.specs) {
            Ok(ty) => {
                let id = self.a.types.intern(ty?);
                self.a.expr_types.insert(t.span, id);
                Some(id)
            }
            Err(d) => {
                self.a.diagnostics.push(*d);
                None
            }
        }
    }

    fn sizeof(&mut self, operand: Span, ty: TypeId) -> Option<TypeId> {
        if self.a.types.size_of(ty, self.a.model).is_none() {
            let shown = self.a.types.display_type(ty);
            self.a.diagnostics.push(no_size(operand, &shown));
            return None;
        }
        Some(self.int(self.a.model.size_t()))
    }

    fn call(&mut self, callee: &Expr, args: &[Expr]) -> Option<TypeId> {
        let ty = self.expr(callee);
        // check the arguments even if the callee is wrong
        let bad_args = args.iter().filter(|a| self.value(a).is_none()).count();
        let ty = ty?;
        let Type::Function(f) = self.a.types.get(ty) else {
            let shown = self.a.types.display_type(ty);
            self.a.diagnostics.push(not_a_function(callee.span, &shown));
            return None;
        };
        let (ret, want) = (f.ret, f.params.len());
        if args.len() < want || (args.len() > want && !f.variadic) {
            let d = wrong_count(callee, args, want, f.variadic, self.named(callee));
            self.a.diagnostics.push(d);
            return None;
        }
        (bad_args == 0).then_some(ret)
    }

    // ---- objects ----------------------------------------------------------------------------------

    /// The symbol that `e`, parentheses aside, names.
    fn named(&self, e: &Expr) -> Option<&Symbol> {
        let mut e = e;
        while let ExprKind::Paren(inner) = &e.kind {
            e = inner;
        }
        let id: SymbolId = self.a.symbol_at(e.span)?;
        Some(self.a.symbols.symbol(id))
    }

    /// Checks that `target` is a modifiable lvalue (ISO C17 6.3.2.1p1). Only the name of an object is one
    /// so far. An undeclared name was already reported.
    fn modifiable(&mut self, target: &Expr, verb: &str) -> Option<()> {
        let mut inner = target;
        while let ExprKind::Paren(e) = &inner.kind {
            inner = e;
        }
        if !matches!(inner.kind, ExprKind::Ident(_)) {
            self.a.diagnostics.push(not_an_object(target.span, verb));
            return None;
        }
        let id = self.a.symbol_at(inner.span)?;
        let sym = self.a.symbols.symbol(id);
        let d = if !matches!(sym.kind, SymbolKind::Variable | SymbolKind::Parameter) {
            not_an_object(target.span, verb)
        } else if self.a.type_of(id)?.is_const {
            modifies_const(sym, inner.span)
        } else {
            return Some(());
        };
        self.a.diagnostics.push(d);
        None
    }
}

// ---- diagnostics ------------------------------------------------------------------------------------

/// `E0310`: assignment, `++` or `--` on a `const` object.
fn modifies_const(sym: &Symbol, span: Span) -> Diagnostic {
    let what = match sym.kind {
        SymbolKind::Parameter => "parameter",
        _ => "variable",
    };
    Diagnostic::error(format!("cannot modify const {what} `{}`", sym.name), span)
        .with_code("E0310")
        .with_label("modified here")
        .with_secondary(sym.first_declaration(), "declared `const` here")
}

/// `E0311`: assignment, `++` or `--` on something that is not an object.
fn not_an_object(span: Span, verb: &str) -> Diagnostic {
    Diagnostic::error(format!("cannot {verb} this expression"), span)
        .with_code("E0311")
        .with_label("not a variable or parameter")
}

/// `E0312`: an integer constant that no type of its list can hold.
fn huge_constant(span: Span) -> Diagnostic {
    Diagnostic::error("integer constant is too large for `long long`", span)
        .with_code("E0312")
        .with_label("does not fit any signed type")
        .with_help("add the suffix `u` to make it unsigned")
}

/// `E0313`: the value of a `void` expression is used.
fn void_value(span: Span) -> Diagnostic {
    Diagnostic::error("expression of type `void` used as a value", span)
        .with_code("E0313")
        .with_label("has no value")
}

/// `E0314`: a function is used without calling it.
fn function_value(span: Span) -> Diagnostic {
    Diagnostic::error(
        "function pointers are not supported by yekc (see docs/c-subset.md, TYPE-15)",
        span,
    )
    .with_code("E0314")
    .with_label("a function can only be called")
}

/// `E0315`: the called expression is not a function.
fn not_a_function(span: Span, ty: &str) -> Diagnostic {
    Diagnostic::error("called expression is not a function", span)
        .with_code("E0315")
        .with_label(format!("has type `{ty}`"))
}

/// `E0316`: too few or too many arguments.
fn wrong_count(
    callee: &Expr,
    args: &[Expr],
    want: usize,
    variadic: bool,
    function: Option<&Symbol>,
) -> Diagnostic {
    let name = function.map_or(String::new(), |f| format!(" to `{}`", f.name));
    let at_least = if variadic { "at least " } else { "" };
    let plural = if want == 1 { "" } else { "s" };
    let d = Diagnostic::error(
        format!(
            "wrong number of arguments{name}: expected {at_least}{want}, found {}",
            args.len()
        ),
        // the first argument too many, or the function if there are too few
        args.get(want).map_or(callee.span, |a| a.span),
    )
    .with_code("E0316")
    .with_label(format!("expected {at_least}{want} argument{plural}"));
    match function {
        Some(f) => d.with_secondary(f.first_declaration(), "declared here"),
        None => d,
    }
}

/// `E0317`: `sizeof` of a type without a size.
fn no_size(span: Span, ty: &str) -> Diagnostic {
    Diagnostic::error(format!("`sizeof` cannot be applied to type `{ty}`"), span)
        .with_code("E0317")
        .with_label("has no size")
}

/// `E0318` and `E0319`: a file-scope initializer has no constant value.
fn bad_constant(e: ConstError) -> Diagnostic {
    let (code, message, label) = match e.kind {
        ConstErrorKind::NotConstant => (
            "E0318",
            "initializer of a file-scope variable is not a constant expression",
            "not constant",
        ),
        ConstErrorKind::Overflow => (
            "E0319",
            "overflow in a constant expression",
            "the result does not fit its type",
        ),
        ConstErrorKind::DivisionByZero => (
            "E0319",
            "division by zero in a constant expression",
            "the right operand is zero",
        ),
        ConstErrorKind::ShiftCount => (
            "E0319",
            "shift count out of range in a constant expression",
            "must be at least 0 and less than the width of the left operand",
        ),
    };
    Diagnostic::error(message, e.span)
        .with_code(code)
        .with_label(label)
}

/// `E0320`: string literals need array types.
fn string_literal(span: Span) -> Diagnostic {
    Diagnostic::error(
        "string literals are not supported yet (see docs/c-subset.md, TYPE-07; planned for Sprint 00-28)",
        span,
    )
    .with_code("E0320")
    .with_label("needs an array type")
}

/// `E0321`: `return e;` in a `void` function.
fn value_from_void(function: &Ident, value: Span) -> Diagnostic {
    Diagnostic::error(
        format!("void function `{}` cannot return a value", function.name),
        value,
    )
    .with_code("E0321")
    .with_label("only `return;` is allowed")
    .with_secondary(function.span, "returns `void`")
}

/// `E0322`: `return;` in a function that returns a value.
fn missing_value(function: &Ident, ret: IntType, span: Span) -> Diagnostic {
    let ty = ret.as_str();
    Diagnostic::error(
        format!("function `{}` must return a value", function.name),
        span,
    )
    .with_code("E0322")
    .with_label(format!("expected a value of type `{ty}`"))
    .with_secondary(function.span, format!("returns `{ty}`"))
}

/// `E0323`: `break` or `continue` that is not in a loop.
fn outside_loop(what: &str, span: Span) -> Diagnostic {
    Diagnostic::error(format!("`{what}` outside of a loop"), span)
        .with_code("E0323")
        .with_label("not inside `while`, `do` or `for`")
}

/// `E0324`: a definition must name its parameters (ISO C17 6.9.1p5).
fn unnamed_parameter(function: &Ident, span: Span) -> Diagnostic {
    Diagnostic::error(
        format!("unnamed parameter in the definition of `{}`", function.name),
        span,
    )
    .with_code("E0324")
    .with_label("needs a name")
}

/// `E0325`: `main` has another type than `int (void)`.
fn wrong_main(span: Span, ty: &str, has_params: bool) -> Diagnostic {
    let d = Diagnostic::error("`main` must be declared as `int main(void)`", span)
        .with_code("E0325")
        .with_label(format!("declared here as `{ty}`"));
    if has_params {
        d.with_note(
            "`int main(int argc, char **argv)` needs pointers (see docs/c-subset.md, TYPE-06; planned for Sprint 00-28)",
        )
    } else {
        d
    }
}
