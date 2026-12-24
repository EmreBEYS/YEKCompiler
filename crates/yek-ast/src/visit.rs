//! A read-only tree walker.
//!
//! Override the `visit_*` methods you care about; call the matching `walk_*` function to continue
//! into the children.

use crate::decl::*;
use crate::expr::*;
use crate::stmt::*;
use crate::{ExternalDecl, TranslationUnit};

/// Callbacks for each node kind. Defaults walk into the children.
pub trait Visitor: Sized {
    /// Visits the root.
    fn visit_unit(&mut self, unit: &TranslationUnit) {
        walk_unit(self, unit);
    }
    /// Visits a function definition.
    fn visit_function(&mut self, f: &FunctionDef) {
        walk_function(self, f);
    }
    /// Visits a declaration.
    fn visit_declaration(&mut self, d: &Declaration) {
        walk_declaration(self, d);
    }
    /// Visits a statement.
    fn visit_stmt(&mut self, s: &Stmt) {
        walk_stmt(self, s);
    }
    /// Visits an expression.
    fn visit_expr(&mut self, e: &Expr) {
        walk_expr(self, e);
    }
    /// Visits a type name (cast or `sizeof`).
    fn visit_type_name(&mut self, t: &TypeName) {
        walk_type_name(self, t);
    }
}

/// Walks the top-level items.
pub fn walk_unit<V: Visitor>(v: &mut V, unit: &TranslationUnit) {
    for item in &unit.items {
        match item {
            ExternalDecl::Function(f) => v.visit_function(f),
            ExternalDecl::Declaration(d) => v.visit_declaration(d),
        }
    }
}

/// Walks specifiers, declarator expressions and the body.
pub fn walk_function<V: Visitor>(v: &mut V, f: &FunctionDef) {
    walk_specs(v, &f.specs);
    walk_declarator(v, &f.declarator);
    walk_block(v, &f.body);
}

/// Walks specifiers, declarators and initializers.
pub fn walk_declaration<V: Visitor>(v: &mut V, d: &Declaration) {
    walk_specs(v, &d.specs);
    for init in &d.declarators {
        walk_declarator(v, &init.declarator);
        if let Some(i) = &init.init {
            walk_initializer(v, i);
        }
    }
}

/// Walks the items of a block.
pub fn walk_block<V: Visitor>(v: &mut V, b: &Block) {
    for item in &b.items {
        match item {
            BlockItem::Decl(d) => v.visit_declaration(d),
            BlockItem::Stmt(s) => v.visit_stmt(s),
        }
    }
}

/// Walks the expressions of an initializer.
pub fn walk_initializer<V: Visitor>(v: &mut V, i: &Initializer) {
    match &i.kind {
        InitializerKind::Expr(e) => v.visit_expr(e),
        InitializerKind::List(items) => items.iter().for_each(|i| walk_initializer(v, i)),
    }
}

/// Walks the expressions inside struct and enum bodies.
pub fn walk_specs<V: Visitor>(v: &mut V, specs: &DeclSpecs) {
    for t in &specs.types {
        match &t.node {
            TypeSpecifier::Struct(s) => {
                for m in s.members.iter().flatten() {
                    walk_specs(v, &m.specs);
                    m.declarators.iter().for_each(|d| walk_declarator(v, d));
                }
            }
            TypeSpecifier::Enum(e) => {
                for en in e.enumerators.iter().flatten() {
                    if let Some(x) = &en.value {
                        v.visit_expr(x);
                    }
                }
            }
            _ => {}
        }
    }
}

fn walk_suffixes<V: Visitor>(v: &mut V, suffixes: &[DeclaratorSuffix]) {
    for s in suffixes {
        match s {
            DeclaratorSuffix::Array { size, .. } => {
                if let Some(e) = size {
                    v.visit_expr(e);
                }
            }
            DeclaratorSuffix::Function(p) => {
                for param in &p.params {
                    walk_specs(v, &param.specs);
                    match &param.declarator {
                        Some(ParamDeclarator::Named(d)) => walk_declarator(v, d),
                        Some(ParamDeclarator::Abstract(a)) => walk_suffixes(v, &a.suffixes),
                        None => {}
                    }
                }
            }
        }
    }
}

fn walk_declarator<V: Visitor>(v: &mut V, d: &Declarator) {
    walk_suffixes(v, &d.suffixes);
}

/// Walks the specifiers and array sizes of a type name.
pub fn walk_type_name<V: Visitor>(v: &mut V, t: &TypeName) {
    walk_specs(v, &t.specs);
    if let Some(a) = &t.declarator {
        walk_suffixes(v, &a.suffixes);
    }
}

/// Walks the children of a statement.
pub fn walk_stmt<V: Visitor>(v: &mut V, s: &Stmt) {
    match &s.kind {
        StmtKind::Compound(b) => walk_block(v, b),
        StmtKind::Expr(e) => e.iter().for_each(|e| v.visit_expr(e)),
        StmtKind::If {
            cond,
            then,
            otherwise,
        } => {
            v.visit_expr(cond);
            v.visit_stmt(then);
            if let Some(o) = otherwise {
                v.visit_stmt(o);
            }
        }
        StmtKind::While { cond, body } => {
            v.visit_expr(cond);
            v.visit_stmt(body);
        }
        StmtKind::DoWhile { body, cond } => {
            v.visit_stmt(body);
            v.visit_expr(cond);
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            match init {
                ForInit::Decl(d) => v.visit_declaration(d),
                ForInit::Expr(e) => e.iter().for_each(|e| v.visit_expr(e)),
            }
            cond.iter().for_each(|e| v.visit_expr(e));
            step.iter().for_each(|e| v.visit_expr(e));
            v.visit_stmt(body);
        }
        StmtKind::Return(e) => e.iter().for_each(|e| v.visit_expr(e)),
        StmtKind::Continue | StmtKind::Break => {}
    }
}

/// Walks the children of an expression.
pub fn walk_expr<V: Visitor>(v: &mut V, e: &Expr) {
    match &e.kind {
        ExprKind::Ident(_)
        | ExprKind::IntLit(_)
        | ExprKind::CharLit(_)
        | ExprKind::StringLit(_) => {}
        ExprKind::Paren(x) | ExprKind::SizeofExpr(x) => v.visit_expr(x),
        ExprKind::Unary { operand, .. } => v.visit_expr(operand),
        ExprKind::Binary { lhs, rhs, .. } | ExprKind::Assign { lhs, rhs, .. } => {
            v.visit_expr(lhs);
            v.visit_expr(rhs);
        }
        ExprKind::Conditional {
            cond,
            then,
            otherwise,
        } => {
            v.visit_expr(cond);
            v.visit_expr(then);
            v.visit_expr(otherwise);
        }
        ExprKind::Comma(items) => items.iter().for_each(|x| v.visit_expr(x)),
        ExprKind::Cast { ty, operand } => {
            v.visit_type_name(ty);
            v.visit_expr(operand);
        }
        ExprKind::SizeofType(ty) => v.visit_type_name(ty),
        ExprKind::Call { callee, args } => {
            v.visit_expr(callee);
            args.iter().for_each(|x| v.visit_expr(x));
        }
        ExprKind::Index { base, index } => {
            v.visit_expr(base);
            v.visit_expr(index);
        }
        ExprKind::Member { base, .. } => v.visit_expr(base),
    }
}
