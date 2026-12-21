//! The symbol table: symbols, the scope tree and name lookup. (Sprint 00-12)
//!
//! The table is **policy-free**: it stores what it is told and answers lookups, but it does not decide
//! whether a redeclaration is legal. Those C rules live in the passes that fill it ([`crate::collect`]
//! for file scope, Sprint 00-13 for block and parameter scopes).
//!
//! - Symbols live in an arena and are named by [`SymbolId`]; scopes likewise by [`ScopeId`].
//! - Scopes form a tree rooted at the file scope. [`SymbolTable::push_scope`] opens a child of the
//!   current scope and makes it current; [`SymbolTable::pop_scope`] returns to the parent. A popped
//!   scope is **kept** (with its symbols), so later stages can still ask what it contained.
//! - C has several name spaces (ISO C17 6.2.3). [`Namespace::Ordinary`] holds variables, functions,
//!   parameters, typedef names and enumeration constants; [`Namespace::Tag`] holds `struct`/`enum` tags.
//!   Struct members belong to their struct (Sprint 00-29) and labels are outside the subset (STMT-09).
//! - Symbols carry no type yet: the type system (Sprint 00-14) keys its own side table by [`SymbolId`].

use std::collections::HashMap;
use std::fmt::Write as _;

use yek_diagnostics::Span;

/// Index of a [`Symbol`] in its [`SymbolTable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SymbolId(u32);

impl SymbolId {
    /// The arena index.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Index of a [`Scope`] in its [`SymbolTable`]. The file scope is [`ScopeId::FILE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ScopeId(u32);

impl ScopeId {
    /// The file scope, the root of every table.
    pub const FILE: ScopeId = ScopeId(0);

    /// The arena index.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A C name space (ISO C17 6.2.3). The same spelling may name one entity in each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Namespace {
    /// Variables, functions, parameters, typedef names, enumeration constants.
    Ordinary,
    /// `struct` and `enum` tags.
    Tag,
}

impl Namespace {
    /// Lower-case name used in dumps.
    pub fn as_str(self) -> &'static str {
        match self {
            Namespace::Ordinary => "ordinary",
            Namespace::Tag => "tag",
        }
    }
}

/// What a symbol names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolKind {
    /// A function (declared by a prototype or a definition).
    Function,
    /// An object: a file-scope or local variable.
    Variable,
    /// A function parameter.
    Parameter,
    /// A name introduced by `typedef` (TYPE-10, Sprint 00-29).
    Typedef,
    /// An enumeration constant (TYPE-09, Sprint 00-29).
    EnumConstant,
    /// A `struct` tag (TYPE-08, Sprint 00-29); lives in [`Namespace::Tag`].
    StructTag,
    /// An `enum` tag (TYPE-09, Sprint 00-29); lives in [`Namespace::Tag`].
    EnumTag,
}

impl SymbolKind {
    /// The name space this kind of symbol is entered in.
    pub fn namespace(self) -> Namespace {
        match self {
            SymbolKind::StructTag | SymbolKind::EnumTag => Namespace::Tag,
            _ => Namespace::Ordinary,
        }
    }

    /// Phrase used in diagnostics: "a function", "a variable", ...
    pub fn describe(self) -> &'static str {
        match self {
            SymbolKind::Function => "a function",
            SymbolKind::Variable => "a variable",
            SymbolKind::Parameter => "a parameter",
            SymbolKind::Typedef => "a typedef name",
            SymbolKind::EnumConstant => "an enumeration constant",
            SymbolKind::StructTag => "a struct tag",
            SymbolKind::EnumTag => "an enum tag",
        }
    }

    /// Lower-case name used in dumps.
    pub fn as_str(self) -> &'static str {
        match self {
            SymbolKind::Function => "function",
            SymbolKind::Variable => "variable",
            SymbolKind::Parameter => "parameter",
            SymbolKind::Typedef => "typedef",
            SymbolKind::EnumConstant => "enum-constant",
            SymbolKind::StructTag => "struct-tag",
            SymbolKind::EnumTag => "enum-tag",
        }
    }
}

/// One declared entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// The identifier.
    pub name: String,
    /// What it names; also fixes its [`Namespace`].
    pub kind: SymbolKind,
    /// The scope it was declared in.
    pub scope: ScopeId,
    /// Name span of every declaration, in source order; never empty. The first is the one that
    /// created the symbol.
    pub declarations: Vec<Span>,
    /// Name span of the definition, once there is one (a function body, an initialized variable).
    pub definition: Option<Span>,
}

impl Symbol {
    /// The name space the symbol lives in.
    pub fn namespace(&self) -> Namespace {
        self.kind.namespace()
    }

    /// Name span of the first declaration.
    pub fn first_declaration(&self) -> Span {
        self.declarations[0]
    }

    /// True once a definition was recorded.
    pub fn is_defined(&self) -> bool {
        self.definition.is_some()
    }
}

/// The kind of region a scope covers (ISO C17 6.2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScopeKind {
    /// The whole translation unit.
    File,
    /// A function definition: its parameters and the outermost block of its body (they share one scope).
    Function,
    /// The parameter list of a prototype that is not a definition.
    Prototype,
    /// A compound statement.
    Block,
    /// The declaration in the first clause of a `for`, which encloses the loop body.
    For,
}

impl ScopeKind {
    /// Lower-case name used in dumps.
    pub fn as_str(self) -> &'static str {
        match self {
            ScopeKind::File => "file",
            ScopeKind::Function => "function",
            ScopeKind::Prototype => "prototype",
            ScopeKind::Block => "block",
            ScopeKind::For => "for",
        }
    }
}

/// A region of the program in which declared names are visible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    /// What the scope covers.
    pub kind: ScopeKind,
    /// The enclosing scope; `None` only for the file scope.
    pub parent: Option<ScopeId>,
    /// Source region, if known (the file scope of an empty table has an empty span).
    pub span: Span,
    /// Child scopes in the order they were opened.
    pub children: Vec<ScopeId>,
    /// Symbols declared directly in this scope, in declaration order.
    pub symbols: Vec<SymbolId>,
    names: HashMap<(Namespace, String), SymbolId>,
}

/// [`SymbolTable::insert`] found the name already declared in the current scope and name space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlreadyDeclared(pub SymbolId);

/// Symbols and the scope tree of one translation unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolTable {
    symbols: Vec<Symbol>,
    scopes: Vec<Scope>,
    /// Open scopes, outermost first; never empty (the file scope stays open).
    stack: Vec<ScopeId>,
}

impl Default for SymbolTable {
    fn default() -> SymbolTable {
        SymbolTable::new()
    }
}

impl SymbolTable {
    /// An empty table whose current scope is the file scope.
    pub fn new() -> SymbolTable {
        SymbolTable::with_file_span(Span::default())
    }

    /// An empty table whose file scope covers `span`.
    pub fn with_file_span(span: Span) -> SymbolTable {
        SymbolTable {
            symbols: Vec::new(),
            scopes: vec![Scope {
                kind: ScopeKind::File,
                parent: None,
                span,
                children: Vec::new(),
                symbols: Vec::new(),
                names: HashMap::new(),
            }],
            stack: vec![ScopeId::FILE],
        }
    }

    // ---- scopes -----------------------------------------------------------------------------------

    /// The innermost open scope.
    pub fn current_scope(&self) -> ScopeId {
        *self.stack.last().expect("the file scope is always open")
    }

    /// Number of open scopes, the file scope included (so at least 1).
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// Opens a scope nested in the current one and makes it current.
    ///
    /// Panics if `kind` is [`ScopeKind::File`]: there is exactly one file scope.
    pub fn push_scope(&mut self, kind: ScopeKind, span: Span) -> ScopeId {
        assert!(kind != ScopeKind::File, "only the root can be a file scope");
        let parent = self.current_scope();
        let id = ScopeId(u32::try_from(self.scopes.len()).expect("too many scopes"));
        self.scopes.push(Scope {
            kind,
            parent: Some(parent),
            span,
            children: Vec::new(),
            symbols: Vec::new(),
            names: HashMap::new(),
        });
        self.scopes[parent.index()].children.push(id);
        self.stack.push(id);
        id
    }

    /// Closes the current scope and returns it; its parent becomes current. The scope and its symbols
    /// stay in the table.
    ///
    /// Panics if only the file scope is open.
    pub fn pop_scope(&mut self) -> ScopeId {
        assert!(self.stack.len() > 1, "cannot pop the file scope");
        self.stack.pop().expect("checked above")
    }

    /// The scope with this id. Panics if the id belongs to another table.
    pub fn scope(&self, id: ScopeId) -> &Scope {
        &self.scopes[id.index()]
    }

    /// Every scope ever opened, file scope first, in opening order.
    pub fn scopes(&self) -> impl ExactSizeIterator<Item = (ScopeId, &Scope)> {
        self.scopes
            .iter()
            .enumerate()
            .map(|(i, s)| (ScopeId(i as u32), s))
    }

    /// `scope` and its ancestors, innermost first, ending with the file scope.
    pub fn ancestors(&self, scope: ScopeId) -> impl Iterator<Item = ScopeId> + '_ {
        std::iter::successors(Some(scope), move |s| self.scope(*s).parent)
    }

    // ---- symbols ----------------------------------------------------------------------------------

    /// Declares `name` in the current scope.
    ///
    /// Fails, changing nothing, if the name is already declared in the current scope and in the name
    /// space of `kind`; the caller decides whether that is a legal redeclaration (then it calls
    /// [`add_declaration`](Self::add_declaration)) or an error. A name declared in an *outer* scope is
    /// shadowed, not an error.
    pub fn insert(
        &mut self,
        name: &str,
        kind: SymbolKind,
        span: Span,
    ) -> Result<SymbolId, AlreadyDeclared> {
        let scope = self.current_scope();
        let key = (kind.namespace(), name.to_owned());
        if let Some(&existing) = self.scopes[scope.index()].names.get(&key) {
            return Err(AlreadyDeclared(existing));
        }
        let id = SymbolId(u32::try_from(self.symbols.len()).expect("too many symbols"));
        self.symbols.push(Symbol {
            name: name.to_owned(),
            kind,
            scope,
            declarations: vec![span],
            definition: None,
        });
        let s = &mut self.scopes[scope.index()];
        s.names.insert(key, id);
        s.symbols.push(id);
        Ok(id)
    }

    /// Records another declaration of an existing symbol (e.g. a second prototype).
    pub fn add_declaration(&mut self, id: SymbolId, span: Span) {
        self.symbols[id.index()].declarations.push(span);
    }

    /// Records the definition of a symbol. Returns the earlier definition, leaving it in place, if the
    /// symbol was already defined.
    pub fn define(&mut self, id: SymbolId, span: Span) -> Result<(), Span> {
        let sym = &mut self.symbols[id.index()];
        match sym.definition {
            Some(previous) => Err(previous),
            None => {
                sym.definition = Some(span);
                Ok(())
            }
        }
    }

    /// The symbol with this id. Panics if the id belongs to another table.
    pub fn symbol(&self, id: SymbolId) -> &Symbol {
        &self.symbols[id.index()]
    }

    /// Every symbol in declaration order.
    pub fn symbols(&self) -> impl ExactSizeIterator<Item = (SymbolId, &Symbol)> {
        self.symbols
            .iter()
            .enumerate()
            .map(|(i, s)| (SymbolId(i as u32), s))
    }

    /// Number of symbols.
    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    /// True if no symbol was declared.
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }

    // ---- lookup -----------------------------------------------------------------------------------

    /// Finds `name` in `ns` as seen from the current scope: the innermost declaration wins.
    pub fn lookup(&self, name: &str, ns: Namespace) -> Option<SymbolId> {
        self.lookup_from(self.current_scope(), name, ns)
    }

    /// Finds `name` in `ns` as seen from `scope` (which need not be open).
    pub fn lookup_from(&self, scope: ScopeId, name: &str, ns: Namespace) -> Option<SymbolId> {
        let key = (ns, name.to_owned());
        self.ancestors(scope)
            .find_map(|s| self.scope(s).names.get(&key).copied())
    }

    /// Finds `name` in `ns` declared directly in `scope`, ignoring enclosing scopes.
    pub fn lookup_in(&self, scope: ScopeId, name: &str, ns: Namespace) -> Option<SymbolId> {
        self.scope(scope).names.get(&(ns, name.to_owned())).copied()
    }

    /// Finds `name` in `ns` declared directly in the current scope.
    pub fn lookup_current(&self, name: &str, ns: Namespace) -> Option<SymbolId> {
        self.lookup_in(self.current_scope(), name, ns)
    }

    // ---- dump -------------------------------------------------------------------------------------

    /// A text form of the scope tree for tests and debugging. Spans are byte offsets.
    ///
    /// ```text
    /// scope 0 file 0..40
    ///   function main decl 4..8 def 4..8
    ///   scope 1 function 8..40
    /// ```
    /// The format is not stable between sprints.
    pub fn dump(&self) -> String {
        let mut out = String::new();
        self.dump_scope(ScopeId::FILE, 0, &mut out);
        out
    }

    fn dump_scope(&self, id: ScopeId, indent: usize, out: &mut String) {
        let s = self.scope(id);
        let pad = "  ".repeat(indent);
        let _ = writeln!(
            out,
            "{pad}scope {} {} {}..{}",
            id.0,
            s.kind.as_str(),
            s.span.start,
            s.span.end
        );
        for &sym_id in &s.symbols {
            let sym = self.symbol(sym_id);
            let decls: Vec<String> = sym
                .declarations
                .iter()
                .map(|d| format!("{}..{}", d.start, d.end))
                .collect();
            let _ = write!(
                out,
                "{pad}  {} {} decl {}",
                sym.kind.as_str(),
                sym.name,
                decls.join(",")
            );
            if let Some(d) = sym.definition {
                let _ = write!(out, " def {}..{}", d.start, d.end);
            }
            out.push('\n');
        }
        for &child in &s.children {
            self.dump_scope(child, indent + 1, out);
        }
    }
}
