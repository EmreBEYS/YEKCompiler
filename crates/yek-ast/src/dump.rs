//! Compact S-expression text form of the tree, for tests and debugging. Spans are not printed.
//!
//! Examples: `(+ (int 1) (* (id a) (int 2)))`, `(if (id x) (return (int 1)) (break))`.
//! The format is for humans and golden tests; it is not a stable interchange format.

use crate::decl::*;
use crate::expr::*;
use crate::stmt::*;
use crate::{ExternalDecl, TranslationUnit};

/// Prints the whole file, one top-level item per line.
pub fn dump_unit(unit: &TranslationUnit) -> String {
    unit.items
        .iter()
        .map(|i| match i {
            ExternalDecl::Function(f) => dump_function(f),
            ExternalDecl::Declaration(d) => dump_declaration(d),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Prints an expression.
pub fn dump_expr(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Ident(n) => format!("(id {n})"),
        ExprKind::IntLit(i) => {
            let suffix = format!(
                "{}{}",
                if i.unsigned { "u" } else { "" },
                "l".repeat(i.longs as usize)
            );
            format!("(int {}{suffix})", i.value)
        }
        ExprKind::CharLit(c) => format!("(char {c})"),
        ExprKind::StringLit(b) => format!("(str {:?})", String::from_utf8_lossy(b)),
        ExprKind::Paren(x) => format!("(paren {})", dump_expr(x)),
        ExprKind::Unary { op, operand } => {
            let name = match op {
                UnaryOp::PreInc => "pre++",
                UnaryOp::PreDec => "pre--",
                UnaryOp::PostInc => "post++",
                UnaryOp::PostDec => "post--",
                UnaryOp::Plus => "u+",
                UnaryOp::Neg => "u-",
                UnaryOp::Deref => "deref",
                UnaryOp::AddrOf => "addr",
                other => other.symbol(),
            };
            format!("({name} {})", dump_expr(operand))
        }
        ExprKind::Binary { op, lhs, rhs } => {
            format!("({} {} {})", op.symbol(), dump_expr(lhs), dump_expr(rhs))
        }
        ExprKind::Assign { op, lhs, rhs } => {
            format!("({} {} {})", op.symbol(), dump_expr(lhs), dump_expr(rhs))
        }
        ExprKind::Conditional {
            cond,
            then,
            otherwise,
        } => format!(
            "(?: {} {} {})",
            dump_expr(cond),
            dump_expr(then),
            dump_expr(otherwise)
        ),
        ExprKind::Comma(items) => format!("(comma {})", join(items.iter().map(dump_expr))),
        ExprKind::Cast { ty, operand } => {
            format!("(cast {} {})", dump_type_name(ty), dump_expr(operand))
        }
        ExprKind::SizeofExpr(x) => format!("(sizeof {})", dump_expr(x)),
        ExprKind::SizeofType(t) => format!("(sizeof-type {})", dump_type_name(t)),
        ExprKind::Call { callee, args } => {
            if args.is_empty() {
                format!("(call {})", dump_expr(callee))
            } else {
                format!(
                    "(call {} {})",
                    dump_expr(callee),
                    join(args.iter().map(dump_expr))
                )
            }
        }
        ExprKind::Index { base, index } => {
            format!("(index {} {})", dump_expr(base), dump_expr(index))
        }
        ExprKind::Member { base, field, arrow } => format!(
            "({} {} {})",
            if *arrow { "->" } else { "." },
            dump_expr(base),
            field.name
        ),
    }
}

/// Prints a statement.
pub fn dump_stmt(s: &Stmt) -> String {
    match &s.kind {
        StmtKind::Compound(b) => dump_block(b),
        StmtKind::Expr(None) => "(empty)".to_string(),
        StmtKind::Expr(Some(e)) => format!("(expr {})", dump_expr(e)),
        StmtKind::If {
            cond,
            then,
            otherwise,
        } => match otherwise {
            Some(o) => format!(
                "(if {} {} {})",
                dump_expr(cond),
                dump_stmt(then),
                dump_stmt(o)
            ),
            None => format!("(if {} {})", dump_expr(cond), dump_stmt(then)),
        },
        StmtKind::While { cond, body } => {
            format!("(while {} {})", dump_expr(cond), dump_stmt(body))
        }
        StmtKind::DoWhile { body, cond } => {
            format!("(do {} {})", dump_stmt(body), dump_expr(cond))
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            let init = match init {
                ForInit::Decl(d) => dump_declaration(d),
                ForInit::Expr(e) => opt(e.as_ref()),
            };
            format!(
                "(for {init} {} {} {})",
                opt(cond.as_ref()),
                opt(step.as_ref()),
                dump_stmt(body)
            )
        }
        StmtKind::Continue => "(continue)".to_string(),
        StmtKind::Break => "(break)".to_string(),
        StmtKind::Return(None) => "(return)".to_string(),
        StmtKind::Return(Some(e)) => format!("(return {})", dump_expr(e)),
    }
}

fn dump_block(b: &Block) -> String {
    let items = b.items.iter().map(|i| match i {
        BlockItem::Decl(d) => dump_declaration(d),
        BlockItem::Stmt(s) => dump_stmt(s),
    });
    if b.items.is_empty() {
        "(block)".to_string()
    } else {
        format!("(block {})", join(items))
    }
}

/// Prints a declaration.
pub fn dump_declaration(d: &Declaration) -> String {
    let mut out = format!("(decl [{}]", dump_specs(&d.specs));
    for init in &d.declarators {
        out.push(' ');
        out.push_str(&dump_declarator(&init.declarator));
        if let Some(i) = &init.init {
            out.push_str(" = ");
            out.push_str(&dump_initializer(i));
        }
    }
    out.push(')');
    out
}

/// Prints a function definition.
pub fn dump_function(f: &FunctionDef) -> String {
    format!(
        "(fn [{}] {} {})",
        dump_specs(&f.specs),
        dump_declarator(&f.declarator),
        dump_block(&f.body)
    )
}

fn dump_initializer(i: &Initializer) -> String {
    match &i.kind {
        InitializerKind::Expr(e) => dump_expr(e),
        InitializerKind::List(items) => format!("{{{}}}", join(items.iter().map(dump_initializer))),
    }
}

fn dump_type_name(t: &TypeName) -> String {
    let mut out = format!("[{}]", dump_specs(&t.specs));
    if let Some(a) = &t.declarator {
        out.push(' ');
        out.push_str(&dump_abstract(&a.pointers, &a.suffixes));
    }
    out
}

fn dump_specs(s: &DeclSpecs) -> String {
    let mut parts: Vec<String> = Vec::new();
    for st in &s.storage {
        parts.push(
            match st.node {
                StorageClass::Typedef => "typedef",
                StorageClass::Extern => "extern",
                StorageClass::Static => "static",
            }
            .to_string(),
        );
    }
    for _ in &s.qualifiers {
        parts.push("const".to_string());
    }
    for t in &s.types {
        parts.push(match &t.node {
            TypeSpecifier::Void => "void".to_string(),
            TypeSpecifier::Char => "char".to_string(),
            TypeSpecifier::Short => "short".to_string(),
            TypeSpecifier::Int => "int".to_string(),
            TypeSpecifier::Long => "long".to_string(),
            TypeSpecifier::Signed => "signed".to_string(),
            TypeSpecifier::Unsigned => "unsigned".to_string(),
            TypeSpecifier::Bool => "_Bool".to_string(),
            TypeSpecifier::TypedefName(n) => format!("typename:{}", n.name),
            TypeSpecifier::Struct(st) => {
                let tag = st.tag.as_ref().map_or("", |t| t.name.as_str());
                match &st.members {
                    None => format!("struct {tag}"),
                    Some(ms) => {
                        let members: Vec<String> = ms
                            .iter()
                            .map(|m| {
                                format!(
                                    "{} {}",
                                    dump_specs(&m.specs),
                                    join(m.declarators.iter().map(dump_declarator))
                                )
                            })
                            .collect();
                        format!("struct {tag} {{{}}}", members.join("; "))
                    }
                }
            }
            TypeSpecifier::Enum(en) => {
                let tag = en.tag.as_ref().map_or("", |t| t.name.as_str());
                match &en.enumerators {
                    None => format!("enum {tag}"),
                    Some(es) => {
                        let items: Vec<String> = es
                            .iter()
                            .map(|e| match &e.value {
                                Some(v) => format!("{}={}", e.name.name, dump_expr(v)),
                                None => e.name.name.clone(),
                            })
                            .collect();
                        format!("enum {tag} {{{}}}", items.join(", "))
                    }
                }
            }
        });
    }
    parts.join(" ")
}

fn dump_pointers(p: &[PointerLevel]) -> String {
    p.iter()
        .map(|l| {
            if l.qualifiers.is_empty() {
                "*"
            } else {
                "*const"
            }
        })
        .collect::<Vec<_>>()
        .join("")
}

fn dump_suffixes(s: &[DeclaratorSuffix]) -> String {
    s.iter()
        .map(|s| match s {
            DeclaratorSuffix::Array { size: None, .. } => "[]".to_string(),
            DeclaratorSuffix::Array { size: Some(e), .. } => format!("[{}]", dump_expr(e)),
            DeclaratorSuffix::Function(p) => {
                let mut items: Vec<String> = p.params.iter().map(dump_param).collect();
                if p.variadic {
                    items.push("...".to_string());
                }
                format!("({})", items.join(", "))
            }
        })
        .collect()
}

fn dump_param(p: &Parameter) -> String {
    let rest = match &p.declarator {
        None => String::new(),
        Some(ParamDeclarator::Named(d)) => format!(" {}", dump_declarator(d)),
        Some(ParamDeclarator::Abstract(a)) => {
            format!(" {}", dump_abstract(&a.pointers, &a.suffixes))
        }
    };
    format!("{}{rest}", dump_specs(&p.specs))
}

fn dump_abstract(p: &[PointerLevel], s: &[DeclaratorSuffix]) -> String {
    format!("{}{}", dump_pointers(p), dump_suffixes(s))
}

fn dump_declarator(d: &Declarator) -> String {
    format!(
        "{}{}{}",
        dump_pointers(&d.pointers),
        d.name.name,
        dump_suffixes(&d.suffixes)
    )
}

fn opt(e: Option<&Expr>) -> String {
    e.map_or_else(|| "_".to_string(), dump_expr)
}

fn join(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(" ")
}
