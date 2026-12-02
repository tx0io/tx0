//! Name resolution within one Go file.
//!
//! [`Scopes::new`] walks a file once and records what every name in it refers to, under
//! the scoping rules of the Go specification: the universe, the package and file blocks,
//! function signatures, blocks and the implicit blocks of `if`, `for`, `switch` and
//! `select` statements and their clauses, and labels, which have a namespace of their own.
//! A local declaration is visible from the end of its specification on, so the `x` on the
//! right of `x := x + 1` is the outer one, and a short variable declaration reuses the
//! names already declared in the same block instead of declaring them again.
//!
//! Only one file is seen. A name that is not declared in it may come from another file of
//! the package, so it resolves to [`Target::Unknown`], and rules stay silent on unknown
//! names. A predeclared name such as `len` resolves to [`Target::Builtin`] when the file
//! neither declares it nor has a dot import or an import whose name cannot be read off its
//! path, either of which could provide it. Another file of the package can still declare
//! a function named like a builtin, as older code did with `min` and `max`, so a rule
//! that relies on a builtin answer should be one where that would be harmless.

use std::rc::Rc;
use tx0_syntax::FastMap;

use tx0_go::kind::{
    ALIAS_SPEC, BINARY_EXPR, BLOCK, BREAK_STMT, CASE_CLAUSE, COLON_EQ, COMM_CLAUSE, CONST_DECL, CONST_SPEC,
    CONTINUE_STMT, DOT, ELLIPSIS, EXPR_LIST, FOR_STMT, FUNC_DECL, FUNC_LIT, GOTO_STMT, IDENT, IF_STMT,
    IMPORT_DECL, IMPORT_SPEC, KEYED_ELEMENT, LABELED_STMT, LITERAL, NAME, PARAM_DECL, PARAM_LIST, PLUS,
    RANGE_CLAUSE, RECEIVER, RESULT, SELECT_STMT, SELECTOR_EXPR, SHORT_VAR_DECL, STRING, SWITCH_STMT,
    TYPE_ARGS, TYPE_DECL, TYPE_NAME, TYPE_PARAM, TYPE_PARAMS, TYPE_SPEC, TYPE_SWITCH_STMT, VAR_DECL,
    VAR_SPEC,
};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, TokenId};

use crate::syntax::{operator, string_value, unparen};

/// The predeclared identifiers of the universe block.
pub(crate) const BUILTINS: [&str; 44] = [
    "any",
    "append",
    "bool",
    "byte",
    "cap",
    "clear",
    "close",
    "comparable",
    "complex",
    "complex128",
    "complex64",
    "copy",
    "delete",
    "error",
    "false",
    "float32",
    "float64",
    "imag",
    "int",
    "int16",
    "int32",
    "int64",
    "int8",
    "iota",
    "len",
    "make",
    "max",
    "min",
    "new",
    "nil",
    "panic",
    "print",
    "println",
    "real",
    "recover",
    "rune",
    "string",
    "true",
    "uint",
    "uint16",
    "uint32",
    "uint64",
    "uint8",
    "uintptr",
];

/// What a name refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target<'a> {
    /// A package imported by this file.
    Import(Import<'a>),
    /// A constant, variable, type, function or parameter declared in this file.
    Decl(Decl<'a>),
    /// A predeclared identifier such as `len`, `error` or `nil`.
    Builtin(&'static str),
    /// Declared in another file, the blank identifier `_`, a field name, or a name that
    /// is not declared at all.
    Unknown,
}

/// An import of a package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Import<'a> {
    /// The `IMPORT_SPEC`.
    pub spec: SyntaxNode<'a>,
    /// The import path, without quotes.
    pub path: &'a [u8],
}

/// A declaration in this file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decl<'a> {
    pub kind: DeclKind,
    /// The declared identifier.
    pub name: SyntaxToken<'a>,
    /// The node that declares the name: a `VAR_SPEC`, `CONST_SPEC`, `SHORT_VAR_DECL`,
    /// `RANGE_CLAUSE`, `PARAM_DECL`, `TYPE_PARAM`, `TYPE_SPEC`, `ALIAS_SPEC` or `FUNC_DECL`.
    /// The symbol of a type switch, `t` in `switch t := x.(type)`, is declared by the
    /// `SHORT_VAR_DECL` of the switch, and a type parameter of a method receiver by its
    /// `TYPE_NAME` inside the receiver.
    pub node: SyntaxNode<'a>,
    /// The type as written in the declaration. Absent when the type is inferred, and for
    /// variadic parameters, whose type is a slice of the written one.
    pub ty: Option<SyntaxNode<'a>>,
    /// The expression that gives the name its value, when the declaration pairs each name
    /// with one expression.
    pub value: Option<SyntaxNode<'a>>,
    /// Declared at the top level of the file rather than inside a function.
    pub package_level: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeclKind {
    Const,
    Var,
    Type,
    Func,
    /// A function parameter.
    Param,
    /// A named result.
    Result,
    /// A method receiver.
    Receiver,
    TypeParam,
}

/// What the names of one file refer to. See the [module documentation](self).
#[derive(Debug)]
pub struct Scopes<'a> {
    tree: &'a SyntaxTree,
    data: Rc<Resolution>,
}

/// What the names of a file refer to, by node and token ids, so it can be kept apart from
/// the tree and shared between rules.
#[derive(Debug, Default)]
pub struct Resolution {
    imports: Vec<NodeId>,
    decls: Vec<Record>,
    /// The identifier tokens that refer to something, sorted by token.
    refs: Vec<(TokenId, Ref)>,
    /// For each token, one more than the position in `refs` that a binary search for it
    /// finds, or 0. Rules resolve names constantly, so the search is done once per token.
    ref_of_token: Vec<u32>,
    /// The label of each `break`, `continue` and `goto` that names one, sorted by token.
    labels: Vec<(TokenId, NodeId)>,
}

#[derive(Clone, Copy, Debug)]
enum Ref {
    Import(u32),
    Decl(u32),
    Builtin(&'static str),
}

#[derive(Clone, Copy, Debug)]
struct Record {
    kind: DeclKind,
    name: TokenId,
    node: NodeId,
    ty: Option<NodeId>,
    value: Option<NodeId>,
    package_level: bool,
}

impl<'a> Scopes<'a> {
    /// Resolves every name of a file.
    #[must_use]
    pub fn new(tree: &'a SyntaxTree) -> Self {
        Self { tree, data: Rc::new(Walker::new(tree).run()) }
    }

    /// The names of the file a rule is checking, resolved once for all rules that ask.
    #[must_use]
    pub fn of(cx: &Context<'a>) -> Self {
        Self { tree: cx.tree(), data: cx.shared(|tree| Walker::new(tree).run()) }
    }

    /// What a `NAME` node refers to. A name on the left of a short variable declaration
    /// refers to the variable it declares or, if the block already has one, reuses.
    #[must_use]
    pub fn resolve(&self, name: SyntaxNode<'_>) -> Target<'a> {
        match name.first_token() {
            Some(ident) if name.kind() == NAME => self.resolve_token(ident.id()),
            _ => Target::Unknown,
        }
    }

    /// What the first identifier of a `TYPE_NAME` refers to: the package of `sync.Mutex`,
    /// or the type `T` itself.
    #[must_use]
    pub fn resolve_type_name(&self, type_name: SyntaxNode<'_>) -> Target<'a> {
        match type_name.child_token(IDENT) {
            Some(ident) if type_name.kind() == TYPE_NAME => self.resolve_token(ident.id()),
            _ => Target::Unknown,
        }
    }

    /// The import path and member of `pkg.Member`, written as a selector expression or as
    /// a qualified type name, when `pkg` refers to an import.
    #[must_use]
    pub fn imported(&self, node: SyntaxNode<'_>) -> Option<(&'a [u8], &'a [u8])> {
        let (target, member) = if node.kind() == SELECTOR_EXPR {
            let operand = node.first_child()?;
            (self.resolve(operand), node.child_token(IDENT)?)
        } else if node.kind() == TYPE_NAME {
            let mut idents = node.child_tokens().filter(|t| t.kind() == IDENT);
            let (_, member) = (idents.next()?, idents.next()?);
            (self.resolve_type_name(node), member)
        } else {
            return None;
        };
        match target {
            Target::Import(import) => Some((import.path, self.tree.token(member.id()).text())),
            _ => None,
        }
    }

    /// The labeled statement that a `break`, `continue` or `goto` names.
    #[must_use]
    pub fn label(&self, stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
        let ident = stmt.child_token(IDENT)?.id();
        let index = self.data.labels.binary_search_by_key(&ident, |&(token, _)| token).ok()?;
        Some(self.tree.node(self.data.labels[index].1))
    }

    /// The value of a constant string expression: a string literal, a concatenation of
    /// such, or a constant declared in this file with such a value.
    #[must_use]
    pub fn constant_string(&self, expr: SyntaxNode<'_>) -> Option<Vec<u8>> {
        /// How many constants may refer to each other before the search gives up.
        const MAX_INDIRECTIONS: u8 = 8;
        /// How many parts the search looks at, at most: constants that each add up several
        /// others would otherwise take time exponential in the indirections.
        const MAX_PARTS: usize = 10_000;
        let mut value = Vec::new();
        let mut parts = vec![(expr, 0)];
        let mut seen = 0;
        while let Some((part, indirections)) = parts.pop() {
            seen += 1;
            if seen > MAX_PARTS {
                return None;
            }
            let part = unparen(part);
            match part.kind() {
                k if k == LITERAL => value.extend(string_value(part.child_token(STRING)?.text())?),
                k if k == BINARY_EXPR && operator(part) == Some(PLUS) => {
                    let mut operands = part.children();
                    let (left, right) = (operands.next()?, operands.next()?);
                    parts.extend([(right, indirections), (left, indirections)]);
                }
                k if k == NAME && indirections < MAX_INDIRECTIONS => match self.resolve(part) {
                    Target::Decl(Decl { kind: DeclKind::Const, value: Some(constant), .. }) => {
                        parts.push((constant, indirections + 1));
                    }
                    _ => return None,
                },
                _ => return None,
            }
        }
        Some(value)
    }

    fn resolve_token(&self, ident: TokenId) -> Target<'a> {
        let Some(index) =
            self.data.ref_of_token.get(ident.0 as usize).and_then(|&i| (i as usize).checked_sub(1))
        else {
            return Target::Unknown;
        };
        match self.data.refs[index].1 {
            Ref::Import(i) => {
                let spec = self.tree.node(self.data.imports[i as usize]);
                Target::Import(Import { spec, path: import_path(spec).unwrap_or_default() })
            }
            Ref::Decl(i) => {
                let r = self.data.decls[i as usize];
                let node = |id: NodeId| self.tree.node(id);
                Target::Decl(Decl {
                    kind: r.kind,
                    name: self.tree.token(r.name),
                    node: node(r.node),
                    ty: r.ty.map(node),
                    value: r.value.map(node),
                    package_level: r.package_level,
                })
            }
            Ref::Builtin(name) => Target::Builtin(name),
        }
    }
}

/// The paths of the imports of a file, as [`imports`] reads them, for the triggers of rules.
#[must_use]
pub fn import_paths(tree: &SyntaxTree) -> Vec<Vec<u8>> {
    tree.root()
        .children()
        .filter(|n| n.kind() == IMPORT_DECL)
        .flat_map(SyntaxNode::children)
        .filter(|spec| spec.kind() == IMPORT_SPEC)
        .filter_map(|spec| import_path(spec).map(<[u8]>::to_vec))
        .collect()
}

/// Whether a file imports the package with the given path, under any name. Rules about one
/// package ask this before they resolve names, which most files then do not need.
#[must_use]
pub fn imports(tree: &SyntaxTree, path: &[u8]) -> bool {
    tree.root()
        .children()
        .filter(|n| n.kind() == IMPORT_DECL)
        .flat_map(SyntaxNode::children)
        .any(|spec| spec.kind() == IMPORT_SPEC && import_path(spec) == Some(path))
}

/// The path of an import, without the quotes.
pub(crate) fn import_path(spec: SyntaxNode<'_>) -> Option<&[u8]> {
    let text = spec.child_token(STRING)?.text();
    text.get(1..text.len().checked_sub(1)?)
}

/// The name an import declares when it has no explicit name. That name is the one in the
/// package clause of the imported package, which by convention is the last element of the
/// path. For a major version suffix (`github.com/golang-jwt/jwt/v5`, `gopkg.in/yaml.v3`)
/// the convention is the element before the version, as tools that add imports assume too.
/// An element that is not an identifier after that, as in `go-isatty`, gives no name.
pub(crate) fn default_import_name(path: &[u8]) -> Option<&[u8]> {
    let is_version = |v: &[u8]| v.len() > 1 && v[0] == b'v' && v[1..].iter().all(u8::is_ascii_digit);
    let mut elements = path.rsplit(|&b| b == b'/');
    let mut last = elements.next()?;
    // `/v0` and `/v1` are not version suffixes but names, as in `k8s.io/api/core/v1`
    if is_version(last) && last != b"v0" && last != b"v1" {
        last = elements.next()?;
    }
    // `yaml.v3` of gopkg.in
    if let Some(dot) = last.iter().rposition(|&b| b == b'.')
        && is_version(&last[dot + 1..])
    {
        last = &last[..dot];
    }
    let identifier = last.first().is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        && last.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    identifier.then_some(last)
}

/// A step of the walk. The walk keeps its own stack instead of recursing, because
/// expressions and `else if` chains can nest as deep as the input.
#[derive(Clone, Copy, Debug)]
enum Task {
    Visit(NodeId),
    /// Opens a block.
    Open,
    Close,
    /// Declares the names of a local `VAR_SPEC` or `CONST_SPEC`, after its expressions.
    DeclareSpec(NodeId),
    DeclareShort(NodeId),
    DeclareRange(NodeId),
    /// Declares a local type name, before its definition.
    DeclareType(NodeId),
    /// Declares the type parameters of a function or type, and of a method's receiver.
    DeclareTypeParams(NodeId),
    /// Declares the receiver, parameters and results of a function or function literal.
    DeclareSignature(NodeId),
    /// Declares the symbol of a type switch in one of its clauses.
    Bind(u32),
    /// Resolves the type of a method receiver, whose type arguments are declarations.
    ReceiverType(NodeId),
    OpenLabels,
    CloseLabels,
}

#[derive(Debug, Default)]
struct LabelFrame<'a> {
    defined: Vec<(&'a [u8], NodeId)>,
    used: Vec<(&'a [u8], TokenId)>,
}

struct Walker<'a> {
    tree: &'a SyntaxTree,
    out: Resolution,
    /// For each name, its visible declarations, innermost last, with the depth of the
    /// block that declares each.
    bindings: FastMap<&'a [u8], Vec<(usize, Ref)>>,
    /// The names declared by each open block; the file and package blocks are the first.
    blocks: Vec<Vec<&'a [u8]>>,
    labels: Vec<LabelFrame<'a>>,
    /// Whether a name the file does not declare may be predeclared.
    universe: bool,
    tasks: Vec<Task>,
}

impl<'a> Walker<'a> {
    fn new(tree: &'a SyntaxTree) -> Self {
        Self {
            tree,
            out: Resolution::default(),
            bindings: FastMap::default(),
            blocks: vec![Vec::new()],
            labels: Vec::new(),
            universe: true,
            tasks: Vec::new(),
        }
    }

    fn run(mut self) -> Resolution {
        let root = self.tree.root();
        for item in root.children() {
            self.declare_top_level(item);
        }
        self.push(root.children().filter(|n| n.kind() != IMPORT_DECL).map(|n| Task::Visit(n.id())));
        while let Some(task) = self.tasks.pop() {
            self.step(task);
        }
        self.out.refs.sort_by_key(|&(token, _)| token);
        self.out.labels.sort_by_key(|&(token, _)| token);
        let mut table = vec![0; self.tree.tokens().len()];
        for &(token, _) in &self.out.refs {
            if let (Some(slot), Ok(index)) = (
                table.get_mut(token.0 as usize),
                self.out.refs.binary_search_by_key(&token, |&(token, _)| token),
            ) {
                *slot = u32::try_from(index + 1).unwrap_or(0);
            }
        }
        self.out.ref_of_token = table;
        self.out
    }

    /// Schedules tasks to run in the given order, before the tasks already scheduled.
    fn push(&mut self, tasks: impl IntoIterator<Item = Task>) {
        let start = self.tasks.len();
        self.tasks.extend(tasks);
        self.tasks[start..].reverse();
    }

    fn node(&self, id: NodeId) -> SyntaxNode<'a> {
        self.tree.node(id)
    }

    fn local(&self) -> bool {
        self.blocks.len() > 1
    }

    fn declare_top_level(&mut self, item: SyntaxNode<'a>) {
        match item.kind() {
            k if k == IMPORT_DECL => {
                for spec in item.children().filter(|n| n.kind() == IMPORT_SPEC) {
                    self.declare_import(spec);
                }
            }
            k if k == CONST_DECL || k == VAR_DECL => {
                for spec in item.children().filter(|n| [CONST_SPEC, VAR_SPEC].contains(&n.kind())) {
                    self.declare_spec(spec, true);
                }
            }
            k if k == TYPE_DECL => {
                for spec in item.children().filter(|n| [TYPE_SPEC, ALIAS_SPEC].contains(&n.kind())) {
                    self.declare_type(spec, true);
                }
            }
            k if k == FUNC_DECL && item.child(RECEIVER).is_none() => {
                if let Some(name) = item.child_token(IDENT).filter(|t| t.text() != b"init") {
                    self.declare(DeclKind::Func, name, item, None, None, true);
                }
            }
            _ => {}
        }
    }

    fn declare_import(&mut self, spec: SyntaxNode<'a>) {
        let Some(path) = import_path(spec) else { return };
        let name = match spec.child_token(IDENT) {
            Some(alias) => Some(alias.text()),
            None if spec.child_token(DOT).is_some() => None,
            None => default_import_name(path),
        };
        match name {
            Some(b"_") => {}
            Some(name) => {
                let index = index_u32(self.out.imports.len());
                self.out.imports.push(spec.id());
                self.bind(name, Ref::Import(index));
            }
            // a dot import may declare any name, so the universe names are not certain
            None if spec.child_token(DOT).is_some() => self.universe = false,
            // an import whose name is not known cannot be `true` or `len` in practice
            None => {}
        }
    }

    fn step(&mut self, task: Task) {
        match task {
            Task::Visit(id) => self.visit(self.node(id)),
            Task::Open => self.blocks.push(Vec::new()),
            Task::Close => {
                for name in self.blocks.pop().unwrap_or_default() {
                    if let Some(shadows) = self.bindings.get_mut(name) {
                        shadows.pop();
                    }
                }
            }
            Task::DeclareSpec(id) => self.declare_spec(self.node(id), false),
            Task::DeclareShort(id) => self.declare_short(self.node(id)),
            Task::DeclareRange(id) => self.declare_range(self.node(id)),
            Task::DeclareType(id) => self.declare_type(self.node(id), false),
            Task::DeclareTypeParams(id) => self.declare_type_params(self.node(id)),
            Task::DeclareSignature(id) => self.declare_signature(self.node(id)),
            Task::Bind(index) => {
                let r = self.out.decls[index as usize];
                self.bind(self.tree.token(r.name).text(), Ref::Decl(index));
            }
            Task::ReceiverType(id) => {
                if let Some(type_name) = self.node(id).descendants().find(|n| n.kind() == TYPE_NAME) {
                    self.reference_first(type_name);
                }
            }
            Task::OpenLabels => self.labels.push(LabelFrame::default()),
            Task::CloseLabels => {
                let frame = self.labels.pop().unwrap_or_default();
                for (name, token) in frame.used {
                    if let Some(&(_, stmt)) = frame.defined.iter().find(|(n, _)| *n == name) {
                        self.out.labels.push((token, stmt));
                    }
                }
            }
        }
    }

    fn visit(&mut self, node: SyntaxNode<'a>) {
        let kind = node.kind();
        let children = node.children().map(|n| Task::Visit(n.id()));
        match kind {
            k if k == NAME => {
                if let Some(ident) = node.first_token() {
                    self.reference(ident);
                }
            }
            k if k == TYPE_NAME => {
                self.reference_first(node);
                self.push(children);
            }
            k if k == VAR_SPEC || k == CONST_SPEC => {
                let declare = self.local().then_some(Task::DeclareSpec(node.id()));
                self.push(children.chain(declare));
            }
            k if k == TYPE_SPEC || k == ALIAS_SPEC => {
                let declare = self.local().then_some(Task::DeclareType(node.id()));
                let params = Task::DeclareTypeParams(node.id());
                self.push(
                    declare.into_iter().chain([Task::Open, params]).chain(children).chain([Task::Close]),
                );
            }
            k if k == SHORT_VAR_DECL => {
                let right = node.children().nth(1).map(|n| Task::Visit(n.id()));
                self.push(right.into_iter().chain([Task::DeclareShort(node.id())]));
            }
            k if k == RANGE_CLAUSE && node.child_token(COLON_EQ).is_some() => {
                let range = node.children().nth(1).map(|n| Task::Visit(n.id()));
                self.push(range.into_iter().chain([Task::DeclareRange(node.id())]));
            }
            k if k == FUNC_DECL || k == FUNC_LIT => self.visit_function(node),
            k if [BLOCK, IF_STMT, FOR_STMT, SWITCH_STMT, SELECT_STMT, CASE_CLAUSE, COMM_CLAUSE]
                .contains(&k) =>
            {
                self.push([Task::Open].into_iter().chain(children).chain([Task::Close]));
            }
            k if k == TYPE_SWITCH_STMT => self.visit_type_switch(node),
            k if k == LABELED_STMT => {
                if let (Some(label), Some(frame)) = (node.child_token(IDENT), self.labels.last_mut()) {
                    frame.defined.push((label.text(), node.id()));
                }
                self.push(children);
            }
            k if [BREAK_STMT, CONTINUE_STMT, GOTO_STMT].contains(&k) => {
                if let (Some(label), Some(frame)) = (node.child_token(IDENT), self.labels.last_mut()) {
                    frame.used.push((label.text(), label.id()));
                }
            }
            // The key of `{name: value}` is a field name if the literal is a struct, which
            // only types can tell.
            k if k == KEYED_ELEMENT => {
                let key_is_name = node.first_child().is_some_and(|key| key.kind() == NAME);
                self.push(children.skip(usize::from(key_is_name)));
            }
            _ => self.push(children),
        }
    }

    fn visit_function(&mut self, function: SyntaxNode<'a>) {
        let id = function.id();
        let mut tasks = vec![Task::Open, Task::DeclareTypeParams(id)];
        for part in function.children() {
            match part.kind() {
                k if k == RECEIVER => tasks.push(Task::ReceiverType(part.id())),
                k if k == TYPE_PARAMS || k == PARAM_LIST || k == RESULT => tasks.push(Task::Visit(part.id())),
                _ => {}
            }
        }
        tasks.extend([Task::DeclareSignature(id), Task::OpenLabels]);
        // The body shares the block of the parameters.
        if let Some(body) = function.child(BLOCK) {
            tasks.extend(body.children().map(|n| Task::Visit(n.id())));
        }
        tasks.extend([Task::CloseLabels, Task::Close]);
        self.push(tasks);
    }

    /// `switch [init;] t := x.(type) { case ...: }` declares `t` anew in every clause.
    fn visit_type_switch(&mut self, switch: SyntaxNode<'a>) {
        let mut tasks = vec![Task::Open];
        let mut symbol = None;
        let parts: Vec<SyntaxNode<'a>> = switch.children().filter(|n| n.kind() != CASE_CLAUSE).collect();
        for (i, part) in parts.iter().enumerate() {
            let guard = i + 1 == parts.len();
            if guard && part.kind() == SHORT_VAR_DECL {
                let left = part.first_child().and_then(SyntaxNode::first_child);
                if let Some(name) = left.filter(|n| n.kind() == NAME).and_then(SyntaxNode::first_token) {
                    symbol = self.declare_unbound(DeclKind::Var, name, *part, None, None, false);
                    if let Some(index) = symbol {
                        self.out.refs.push((name.id(), Ref::Decl(index)));
                    }
                }
                tasks.extend(part.children().nth(1).map(|n| Task::Visit(n.id())));
            } else {
                tasks.push(Task::Visit(part.id()));
            }
        }
        for clause in switch.children().filter(|n| n.kind() == CASE_CLAUSE) {
            tasks.push(Task::Open);
            tasks.extend(symbol.map(Task::Bind));
            tasks.extend(clause.children().map(|n| Task::Visit(n.id())));
            tasks.push(Task::Close);
        }
        tasks.push(Task::Close);
        self.push(tasks);
    }

    fn declare_spec(&mut self, spec: SyntaxNode<'a>, package_level: bool) {
        let kind = if spec.kind() == CONST_SPEC { DeclKind::Const } else { DeclKind::Var };
        let ty = spec.children().find(|n| n.kind() != EXPR_LIST && n.kind() != SyntaxKind::ERROR);
        let names: Vec<SyntaxToken<'a>> = spec.child_tokens().filter(|t| t.kind() == IDENT).collect();
        let values: Vec<SyntaxNode<'a>> =
            spec.child(EXPR_LIST).map(|list| list.children().collect()).unwrap_or_default();
        for (i, name) in names.iter().enumerate() {
            let value = paired(&values, names.len(), i);
            self.declare(kind, *name, spec, ty, value, package_level);
        }
    }

    fn declare_type(&mut self, spec: SyntaxNode<'a>, package_level: bool) {
        if let Some(name) = spec.child_token(IDENT) {
            self.declare(DeclKind::Type, name, spec, None, None, package_level);
        }
    }

    /// `a, b := ...` declares the names that are new in the block and assigns to the others.
    fn declare_short(&mut self, decl: SyntaxNode<'a>) {
        let mut lists = decl.children().filter(|n| n.kind() == EXPR_LIST);
        let left: Vec<SyntaxNode<'a>> = lists.next().map(|l| l.children().collect()).unwrap_or_default();
        let right: Vec<SyntaxNode<'a>> = lists.next().map(|l| l.children().collect()).unwrap_or_default();
        for (i, target) in left.iter().enumerate() {
            let Some(name) = target.first_token().filter(|_| target.kind() == NAME) else {
                self.push([Task::Visit(target.id())]);
                continue;
            };
            let depth = self.blocks.len() - 1;
            let existing = self.bindings.get(name.text()).and_then(|s| s.last()).filter(|(d, _)| *d == depth);
            let reused = existing.map(|&(_, r)| r);
            let target = reused.or_else(|| {
                let value = paired(&right, left.len(), i);
                self.declare(DeclKind::Var, name, decl, None, value, false).map(Ref::Decl)
            });
            if let Some(target) = target {
                self.out.refs.push((name.id(), target));
            }
        }
    }

    fn declare_range(&mut self, clause: SyntaxNode<'a>) {
        let Some(list) = clause.child(EXPR_LIST) else { return };
        for target in list.children() {
            match target.first_token().filter(|_| target.kind() == NAME) {
                Some(name) => {
                    if let Some(index) = self.declare(DeclKind::Var, name, clause, None, None, false) {
                        self.out.refs.push((name.id(), Ref::Decl(index)));
                    }
                }
                None => self.push([Task::Visit(target.id())]),
            }
        }
    }

    fn declare_type_params(&mut self, owner: SyntaxNode<'a>) {
        if let Some(params) = owner.child(TYPE_PARAMS) {
            for param in params.children().filter(|n| n.kind() == TYPE_PARAM) {
                let constraint = param.children().next();
                for name in param.child_tokens().filter(|t| t.kind() == IDENT) {
                    self.declare(DeclKind::TypeParam, name, param, constraint, None, false);
                }
            }
        }
        // `func (l *List[T]) Len()` declares `T`.
        let receiver_args = owner
            .child(RECEIVER)
            .and_then(|r| r.descendants().find(|n| n.kind() == TYPE_NAME))
            .and_then(|t| t.child(TYPE_ARGS));
        for arg in receiver_args.iter().flat_map(|args| args.children()) {
            let mut idents = arg.child_tokens().filter(|t| t.kind() == IDENT);
            if let (Some(name), None, TYPE_NAME) = (idents.next(), idents.next(), arg.kind()) {
                self.declare(DeclKind::TypeParam, name, arg, None, None, false);
            }
        }
    }

    fn declare_signature(&mut self, function: SyntaxNode<'a>) {
        for part in function.children() {
            let kind = match part.kind() {
                k if k == RECEIVER => DeclKind::Receiver,
                k if k == PARAM_LIST => DeclKind::Param,
                k if k == RESULT => DeclKind::Result,
                _ => continue,
            };
            for param in part.children().filter(|n| n.kind() == PARAM_DECL) {
                let variadic = param.child_token(ELLIPSIS).is_some();
                let ty = param.children().next().filter(|_| !variadic);
                for name in param.child_tokens().filter(|t| t.kind() == IDENT) {
                    self.declare(kind, name, param, ty, None, false);
                }
            }
        }
    }

    /// Records a declaration and binds its name in the current block. The blank
    /// identifier declares nothing.
    fn declare(
        &mut self,
        kind: DeclKind,
        name: SyntaxToken<'a>,
        node: SyntaxNode<'a>,
        ty: Option<SyntaxNode<'a>>,
        value: Option<SyntaxNode<'a>>,
        package_level: bool,
    ) -> Option<u32> {
        let index = self.declare_unbound(kind, name, node, ty, value, package_level)?;
        self.bind(name.text(), Ref::Decl(index));
        Some(index)
    }

    fn declare_unbound(
        &mut self,
        kind: DeclKind,
        name: SyntaxToken<'a>,
        node: SyntaxNode<'a>,
        ty: Option<SyntaxNode<'a>>,
        value: Option<SyntaxNode<'a>>,
        package_level: bool,
    ) -> Option<u32> {
        if name.text() == b"_" {
            return None;
        }
        let index = index_u32(self.out.decls.len());
        self.out.decls.push(Record {
            kind,
            name: name.id(),
            node: node.id(),
            ty: ty.map(SyntaxNode::id),
            value: value.map(SyntaxNode::id),
            package_level,
        });
        Some(index)
    }

    fn bind(&mut self, name: &'a [u8], target: Ref) {
        let depth = self.blocks.len() - 1;
        self.blocks[depth].push(name);
        self.bindings.entry(name).or_default().push((depth, target));
    }

    fn reference(&mut self, ident: SyntaxToken<'a>) {
        let name = ident.text();
        let declared = self.bindings.get(name).and_then(|s| s.last()).map(|&(_, target)| target);
        let builtin = || BUILTINS.iter().find(|b| b.as_bytes() == name).map(|b| Ref::Builtin(b));
        if let Some(target) = declared.or_else(|| self.universe.then(builtin).flatten()) {
            self.out.refs.push((ident.id(), target));
        }
    }

    fn reference_first(&mut self, type_name: SyntaxNode<'a>) {
        if let Some(ident) = type_name.child_token(IDENT) {
            self.reference(ident);
        }
    }
}

/// The value of the `i`th of `names` names, if every name has its own.
fn paired<'a>(values: &[SyntaxNode<'a>], names: usize, i: usize) -> Option<SyntaxNode<'a>> {
    (values.len() == names).then(|| values[i])
}

fn index_u32(index: usize) -> u32 {
    u32::try_from(index).expect("a syntax tree has fewer than 2^32 nodes")
}
