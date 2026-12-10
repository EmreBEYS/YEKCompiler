//! Tests for the AST: construction helpers, dump format, visitor and consistency with docs/grammar.md.
//! There is no parser yet (Sprint 00-07+), so trees are built by hand.

use yek_ast::dump::{dump_declaration, dump_expr, dump_function, dump_stmt, dump_unit};
use yek_ast::visit::{walk_expr, walk_stmt};
use yek_ast::*;

fn sp(a: u32, b: u32) -> Span {
    Span::new(a, b)
}
fn e(kind: ExprKind) -> Expr {
    Expr::new(kind, sp(0, 0))
}
fn id(n: &str) -> Expr {
    e(ExprKind::Ident(n.into()))
}
fn int(v: u64) -> Expr {
    e(ExprKind::IntLit(IntLit {
        value: v,
        radix: IntRadix::Decimal,
        unsigned: false,
        longs: 0,
    }))
}
fn bin(op: BinaryOp, l: Expr, r: Expr) -> Expr {
    e(ExprKind::Binary {
        op,
        lhs: Box::new(l),
        rhs: Box::new(r),
    })
}
fn stmt(kind: StmtKind) -> Stmt {
    Stmt::new(kind, sp(0, 0))
}
fn spec<T>(node: T) -> Spanned<T> {
    Spanned {
        node,
        span: sp(0, 0),
    }
}
fn int_specs() -> DeclSpecs {
    DeclSpecs {
        types: vec![spec(TypeSpecifier::Int)],
        ..DeclSpecs::default()
    }
}
fn declarator(name: &str, pointers: usize, suffixes: Vec<DeclaratorSuffix>) -> Declarator {
    Declarator {
        pointers: (0..pointers)
            .map(|_| PointerLevel {
                qualifiers: vec![],
                span: sp(0, 0),
            })
            .collect(),
        name: Ident::new(name, sp(0, 0)),
        suffixes,
        span: sp(0, 0),
    }
}
fn decl(specs: DeclSpecs, items: Vec<(Declarator, Option<Expr>)>) -> Declaration {
    Declaration {
        specs,
        declarators: items
            .into_iter()
            .map(|(declarator, init)| InitDeclarator {
                declarator,
                init: init.map(|e| Initializer {
                    kind: InitializerKind::Expr(e),
                    span: sp(0, 0),
                }),
                span: sp(0, 0),
            })
            .collect(),
        span: sp(0, 0),
    }
}
fn params(list: Vec<Parameter>, variadic: bool) -> DeclaratorSuffix {
    DeclaratorSuffix::Function(ParamList {
        params: list,
        variadic,
        span: sp(0, 0),
    })
}
fn param(specs: DeclSpecs, d: Option<ParamDeclarator>) -> Parameter {
    Parameter {
        specs,
        declarator: d,
        span: sp(0, 0),
    }
}

#[test]
fn expression_dump_shows_structure_not_spans() {
    // a + b * 2
    let t = bin(BinaryOp::Add, id("a"), bin(BinaryOp::Mul, id("b"), int(2)));
    assert_eq!(dump_expr(&t), "(+ (id a) (* (id b) (int 2)))");
    // (a + b) * 2 keeps the Paren node
    let t = bin(
        BinaryOp::Mul,
        e(ExprKind::Paren(Box::new(bin(
            BinaryOp::Add,
            id("a"),
            id("b"),
        )))),
        int(2),
    );
    assert_eq!(dump_expr(&t), "(* (paren (+ (id a) (id b))) (int 2))");
}

#[test]
fn dump_of_every_expression_kind() {
    let un = |op, x| {
        e(ExprKind::Unary {
            op,
            operand: Box::new(x),
        })
    };
    assert_eq!(dump_expr(&un(UnaryOp::PostInc, id("i"))), "(post++ (id i))");
    assert_eq!(dump_expr(&un(UnaryOp::PreDec, id("i"))), "(pre-- (id i))");
    assert_eq!(dump_expr(&un(UnaryOp::Neg, int(1))), "(u- (int 1))");
    assert_eq!(dump_expr(&un(UnaryOp::Not, int(1))), "(! (int 1))");
    assert_eq!(dump_expr(&un(UnaryOp::Deref, id("p"))), "(deref (id p))");
    assert_eq!(dump_expr(&un(UnaryOp::AddrOf, id("x"))), "(addr (id x))");
    let asg = e(ExprKind::Assign {
        op: AssignOp::Add,
        lhs: Box::new(id("x")),
        rhs: Box::new(int(1)),
    });
    assert_eq!(dump_expr(&asg), "(+= (id x) (int 1))");
    let cond = e(ExprKind::Conditional {
        cond: Box::new(id("c")),
        then: Box::new(int(1)),
        otherwise: Box::new(int(2)),
    });
    assert_eq!(dump_expr(&cond), "(?: (id c) (int 1) (int 2))");
    let comma = e(ExprKind::Comma(vec![int(1), int(2), int(3)]));
    assert_eq!(dump_expr(&comma), "(comma (int 1) (int 2) (int 3))");
    let call0 = e(ExprKind::Call {
        callee: Box::new(id("f")),
        args: vec![],
    });
    assert_eq!(dump_expr(&call0), "(call (id f))");
    let call2 = e(ExprKind::Call {
        callee: Box::new(id("f")),
        args: vec![int(1), id("y")],
    });
    assert_eq!(dump_expr(&call2), "(call (id f) (int 1) (id y))");
    let index = e(ExprKind::Index {
        base: Box::new(id("a")),
        index: Box::new(int(0)),
    });
    assert_eq!(dump_expr(&index), "(index (id a) (int 0))");
    let member = |arrow| {
        e(ExprKind::Member {
            base: Box::new(id("s")),
            field: Ident::new("f", sp(0, 0)),
            arrow,
        })
    };
    assert_eq!(dump_expr(&member(false)), "(. (id s) f)");
    assert_eq!(dump_expr(&member(true)), "(-> (id s) f)");
    assert_eq!(dump_expr(&e(ExprKind::CharLit(-1))), "(char -1)");
    assert_eq!(
        dump_expr(&e(ExprKind::StringLit(b"hi\n".to_vec()))),
        "(str \"hi\\n\")"
    );
    let lit = e(ExprKind::IntLit(IntLit {
        value: 7,
        radix: IntRadix::Hex,
        unsigned: true,
        longs: 2,
    }));
    assert_eq!(dump_expr(&lit), "(int 7ull)");
}

#[test]
fn casts_and_sizeof_print_their_type() {
    let ptr_to_char = TypeName {
        specs: DeclSpecs {
            types: vec![spec(TypeSpecifier::Char)],
            ..DeclSpecs::default()
        },
        declarator: Some(AbstractDeclarator {
            pointers: vec![PointerLevel {
                qualifiers: vec![],
                span: sp(0, 0),
            }],
            suffixes: vec![],
            span: sp(0, 0),
        }),
        span: sp(0, 0),
    };
    let cast = e(ExprKind::Cast {
        ty: Box::new(ptr_to_char.clone()),
        operand: Box::new(id("p")),
    });
    assert_eq!(dump_expr(&cast), "(cast [char] * (id p))");
    assert_eq!(
        dump_expr(&e(ExprKind::SizeofType(Box::new(ptr_to_char)))),
        "(sizeof-type [char] *)"
    );
    assert_eq!(
        dump_expr(&e(ExprKind::SizeofExpr(Box::new(id("x"))))),
        "(sizeof (id x))"
    );
}

#[test]
fn statements_dump() {
    let ret = stmt(StmtKind::Return(Some(int(0))));
    let iff = stmt(StmtKind::If {
        cond: id("x"),
        then: Box::new(ret.clone()),
        otherwise: Some(Box::new(stmt(StmtKind::Break))),
    });
    assert_eq!(dump_stmt(&iff), "(if (id x) (return (int 0)) (break))");
    let no_else = stmt(StmtKind::If {
        cond: id("x"),
        then: Box::new(stmt(StmtKind::Continue)),
        otherwise: None,
    });
    assert_eq!(dump_stmt(&no_else), "(if (id x) (continue))");
    assert_eq!(dump_stmt(&stmt(StmtKind::Expr(None))), "(empty)");
    assert_eq!(dump_stmt(&stmt(StmtKind::Return(None))), "(return)");
    let wh = stmt(StmtKind::While {
        cond: id("c"),
        body: Box::new(stmt(StmtKind::Compound(Block::default()))),
    });
    assert_eq!(dump_stmt(&wh), "(while (id c) (block))");
    let dw = stmt(StmtKind::DoWhile {
        body: Box::new(stmt(StmtKind::Expr(Some(id("x"))))),
        cond: id("c"),
    });
    assert_eq!(dump_stmt(&dw), "(do (expr (id x)) (id c))");
}

#[test]
fn for_statement_with_declaration_and_with_empty_clauses() {
    let init = decl(
        int_specs(),
        vec![(declarator("i", 0, vec![]), Some(int(0)))],
    );
    let f = stmt(StmtKind::For {
        init: ForInit::Decl(Box::new(init)),
        cond: Some(bin(BinaryOp::Lt, id("i"), int(3))),
        step: Some(e(ExprKind::Unary {
            op: UnaryOp::PostInc,
            operand: Box::new(id("i")),
        })),
        body: Box::new(stmt(StmtKind::Expr(None))),
    });
    assert_eq!(
        dump_stmt(&f),
        "(for (decl [int] i = (int 0)) (< (id i) (int 3)) (post++ (id i)) (empty))"
    );
    let forever = stmt(StmtKind::For {
        init: ForInit::Expr(None),
        cond: None,
        step: None,
        body: Box::new(stmt(StmtKind::Break)),
    });
    assert_eq!(dump_stmt(&forever), "(for _ _ _ (break))");
}

#[test]
fn declarators_read_correctly() {
    // int *a[3], b;
    let three = DeclaratorSuffix::Array {
        size: Some(Box::new(int(3))),
        span: sp(0, 0),
    };
    let d = decl(
        int_specs(),
        vec![
            (declarator("a", 1, vec![three]), None),
            (declarator("b", 0, vec![]), None),
        ],
    );
    assert_eq!(dump_declaration(&d), "(decl [int] *a[(int 3)] b)");
    // static const unsigned long x;
    let specs = DeclSpecs {
        storage: vec![spec(StorageClass::Static)],
        types: vec![spec(TypeSpecifier::Unsigned), spec(TypeSpecifier::Long)],
        qualifiers: vec![spec(TypeQualifier::Const)],
        span: sp(0, 0),
    };
    assert!(specs.is_const());
    assert!(!specs.is_typedef());
    let d = decl(specs, vec![(declarator("x", 0, vec![]), None)]);
    assert_eq!(
        dump_declaration(&d),
        "(decl [static const unsigned long] x)"
    );
    // type-only declaration: struct S;
    let st = DeclSpecs {
        types: vec![spec(TypeSpecifier::Struct(StructSpec {
            tag: Some(Ident::new("S", sp(0, 0))),
            members: None,
            span: sp(0, 0),
        }))],
        ..DeclSpecs::default()
    };
    assert_eq!(dump_declaration(&decl(st, vec![])), "(decl [struct S])");
}

#[test]
fn struct_and_enum_definitions() {
    let member = StructMember {
        specs: int_specs(),
        declarators: vec![declarator("x", 0, vec![]), declarator("p", 1, vec![])],
        span: sp(0, 0),
    };
    let s = TypeSpecifier::Struct(StructSpec {
        tag: Some(Ident::new("P", sp(0, 0))),
        members: Some(vec![member]),
        span: sp(0, 0),
    });
    let en = TypeSpecifier::Enum(EnumSpec {
        tag: None,
        enumerators: Some(vec![
            Enumerator {
                name: Ident::new("A", sp(0, 0)),
                value: None,
                span: sp(0, 0),
            },
            Enumerator {
                name: Ident::new("B", sp(0, 0)),
                value: Some(int(5)),
                span: sp(0, 0),
            },
        ]),
        span: sp(0, 0),
    });
    let d1 = decl(
        DeclSpecs {
            types: vec![spec(s)],
            ..DeclSpecs::default()
        },
        vec![],
    );
    let d2 = decl(
        DeclSpecs {
            types: vec![spec(en)],
            ..DeclSpecs::default()
        },
        vec![],
    );
    assert_eq!(dump_declaration(&d1), "(decl [struct P {int x *p}])");
    assert_eq!(dump_declaration(&d2), "(decl [enum  {A, B=(int 5)}])");
}

fn main_fn() -> FunctionDef {
    // int main(void) { return 0; }
    let void_param = param(
        DeclSpecs {
            types: vec![spec(TypeSpecifier::Void)],
            ..DeclSpecs::default()
        },
        None,
    );
    FunctionDef {
        specs: int_specs(),
        declarator: declarator("main", 0, vec![params(vec![void_param], false)]),
        body: Block {
            items: vec![BlockItem::Stmt(stmt(StmtKind::Return(Some(int(0)))))],
            span: sp(0, 0),
        },
        span: sp(0, 0),
    }
}

#[test]
fn function_definition_and_translation_unit() {
    let f = main_fn();
    assert!(f.params().expect("has params").is_void());
    assert_eq!(
        dump_function(&f),
        "(fn [int] main(void) (block (return (int 0))))"
    );
    let proto = decl(
        int_specs(),
        vec![(
            declarator(
                "printf",
                0,
                vec![params(
                    vec![param(
                        DeclSpecs {
                            qualifiers: vec![spec(TypeQualifier::Const)],
                            types: vec![spec(TypeSpecifier::Char)],
                            ..DeclSpecs::default()
                        },
                        Some(ParamDeclarator::Abstract(AbstractDeclarator {
                            pointers: vec![PointerLevel {
                                qualifiers: vec![],
                                span: sp(0, 0),
                            }],
                            suffixes: vec![],
                            span: sp(0, 0),
                        })),
                    )],
                    true,
                )],
            ),
            None,
        )],
    );
    let unit = TranslationUnit {
        items: vec![
            ExternalDecl::Declaration(proto),
            ExternalDecl::Function(main_fn()),
        ],
        span: sp(0, 40),
    };
    assert_eq!(
        dump_unit(&unit),
        "(decl [int] printf(const char *, ...))\n(fn [int] main(void) (block (return (int 0))))"
    );
    assert_eq!(unit.items[0].span(), sp(0, 0));
}

#[test]
fn is_void_is_strict() {
    let named_void = ParamList {
        params: vec![param(
            DeclSpecs {
                types: vec![spec(TypeSpecifier::Void)],
                ..DeclSpecs::default()
            },
            Some(ParamDeclarator::Named(declarator("x", 0, vec![]))),
        )],
        variadic: false,
        span: sp(0, 0),
    };
    assert!(!named_void.is_void());
    let empty = ParamList {
        params: vec![],
        variadic: false,
        span: sp(0, 0),
    };
    assert!(!empty.is_void());
}

#[test]
fn is_unary_expr_matches_the_grammar() {
    let unary_like = [
        id("x"),
        int(1),
        e(ExprKind::Paren(Box::new(bin(
            BinaryOp::Add,
            id("a"),
            id("b"),
        )))),
        e(ExprKind::Unary {
            op: UnaryOp::Deref,
            operand: Box::new(id("p")),
        }),
        e(ExprKind::Index {
            base: Box::new(id("a")),
            index: Box::new(int(0)),
        }),
        e(ExprKind::SizeofExpr(Box::new(id("x")))),
    ];
    for x in &unary_like {
        assert!(x.is_unary_expr(), "{}", dump_expr(x));
    }
    let not_unary = [
        bin(BinaryOp::Add, id("a"), id("b")),
        e(ExprKind::Comma(vec![int(1), int(2)])),
        e(ExprKind::Conditional {
            cond: Box::new(id("c")),
            then: Box::new(int(1)),
            otherwise: Box::new(int(2)),
        }),
        e(ExprKind::Assign {
            op: AssignOp::Assign,
            lhs: Box::new(id("a")),
            rhs: Box::new(int(1)),
        }),
    ];
    for x in &not_unary {
        assert!(!x.is_unary_expr(), "{}", dump_expr(x));
    }
}

#[test]
fn visitor_reaches_every_expression_and_statement() {
    #[derive(Default)]
    struct Count {
        idents: Vec<String>,
        stmts: usize,
        decls: usize,
        funcs: usize,
    }
    impl Visitor for Count {
        fn visit_function(&mut self, f: &FunctionDef) {
            self.funcs += 1;
            yek_ast::visit::walk_function(self, f);
        }
        fn visit_declaration(&mut self, d: &Declaration) {
            self.decls += 1;
            yek_ast::visit::walk_declaration(self, d);
        }
        fn visit_stmt(&mut self, s: &Stmt) {
            self.stmts += 1;
            walk_stmt(self, s);
        }
        fn visit_expr(&mut self, x: &Expr) {
            if let ExprKind::Ident(n) = &x.kind {
                self.idents.push(n.clone());
            }
            walk_expr(self, x);
        }
    }
    // int f(void) { int n = a + b; while (n) { n = g(n, c[d]); } for (int i = 0; i < m; i++) ; return (int)n; }
    let int_ty = TypeName {
        specs: int_specs(),
        declarator: None,
        span: sp(0, 0),
    };
    let body = vec![
        BlockItem::Decl(decl(
            int_specs(),
            vec![(
                declarator("n", 0, vec![]),
                Some(bin(BinaryOp::Add, id("a"), id("b"))),
            )],
        )),
        BlockItem::Stmt(stmt(StmtKind::While {
            cond: id("n"),
            body: Box::new(stmt(StmtKind::Compound(Block {
                items: vec![BlockItem::Stmt(stmt(StmtKind::Expr(Some(e(
                    ExprKind::Assign {
                        op: AssignOp::Assign,
                        lhs: Box::new(id("n")),
                        rhs: Box::new(e(ExprKind::Call {
                            callee: Box::new(id("g")),
                            args: vec![
                                id("n2"),
                                e(ExprKind::Index {
                                    base: Box::new(id("c")),
                                    index: Box::new(id("d")),
                                }),
                            ],
                        })),
                    },
                )))))],
                span: sp(0, 0),
            }))),
        })),
        BlockItem::Stmt(stmt(StmtKind::For {
            init: ForInit::Decl(Box::new(decl(
                int_specs(),
                vec![(declarator("i", 0, vec![]), Some(int(0)))],
            ))),
            cond: Some(bin(BinaryOp::Lt, id("i"), id("m"))),
            step: Some(e(ExprKind::Unary {
                op: UnaryOp::PostInc,
                operand: Box::new(id("i")),
            })),
            body: Box::new(stmt(StmtKind::Expr(None))),
        })),
        BlockItem::Stmt(stmt(StmtKind::Return(Some(e(ExprKind::Cast {
            ty: Box::new(int_ty),
            operand: Box::new(id("n")),
        }))))),
    ];
    let mut f = main_fn();
    f.body.items = body;
    let unit = TranslationUnit {
        items: vec![ExternalDecl::Function(f)],
        span: sp(0, 0),
    };
    let mut c = Count::default();
    c.visit_unit(&unit);
    assert_eq!(c.funcs, 1);
    assert_eq!(c.decls, 2, "int n and the for-loop's int i");
    // while, its body block statement, the expression statement, for, its null body, return
    assert_eq!(c.stmts, 6);
    assert_eq!(
        c.idents,
        ["a", "b", "n", "n", "g", "n2", "c", "d", "i", "m", "i", "n"]
    );
}

/// The precedence numbers must follow the table in docs/grammar.md (level L -> 13 - L).
#[test]
fn binary_precedence_follows_the_grammar_table() {
    use BinaryOp::*;
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/grammar.md");
    let doc = std::fs::read_to_string(path).unwrap();
    let all = [
        Mul, Div, Rem, Add, Sub, Shl, Shr, Lt, Gt, Le, Ge, Eq, Ne, BitAnd, BitXor, BitOr, LogAnd,
        LogOr,
    ];
    let mut checked = 0;
    for line in doc.lines().filter(|l| l.starts_with("| ")) {
        let masked = line.replace("\\|", "\u{1}");
        let cells: Vec<&str> = masked.trim_matches('|').split('|').map(str::trim).collect();
        let Ok(level) = cells[0].parse::<u8>() else {
            continue;
        };
        if !(3..=12).contains(&level) {
            continue;
        }
        for sym in cells[1]
            .split(|c: char| c == '`' || c.is_whitespace())
            .filter(|s| !s.is_empty())
        {
            let sym = sym.replace('\u{1}', "|");
            let op = all
                .iter()
                .find(|o| o.symbol() == sym)
                .unwrap_or_else(|| panic!("grammar operator {sym} missing from BinaryOp"));
            assert_eq!(op.precedence(), 13 - level, "operator {sym}");
            checked += 1;
        }
    }
    assert_eq!(checked, all.len(), "every BinaryOp appears in the table");
}

#[test]
fn compound_assignment_maps_to_its_binary_operator() {
    assert_eq!(AssignOp::Assign.binary_op(), None);
    assert_eq!(AssignOp::Add.binary_op(), Some(BinaryOp::Add));
    assert_eq!(AssignOp::Shr.binary_op(), Some(BinaryOp::Shr));
    for op in [
        AssignOp::Mul,
        AssignOp::Div,
        AssignOp::Rem,
        AssignOp::Sub,
        AssignOp::Shl,
        AssignOp::BitAnd,
        AssignOp::BitXor,
        AssignOp::BitOr,
    ] {
        let bin = op.binary_op().unwrap();
        assert_eq!(format!("{}=", bin.symbol()), op.symbol());
    }
}

#[test]
fn unary_symbols_and_postfix_flag() {
    assert_eq!(UnaryOp::PreInc.symbol(), "++");
    assert_eq!(UnaryOp::PostDec.symbol(), "--");
    assert!(UnaryOp::PostInc.is_postfix());
    assert!(!UnaryOp::PreInc.is_postfix());
    assert_eq!(UnaryOp::BitNot.symbol(), "~");
}
