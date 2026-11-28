//! Name resolution within one Python file.
//!
//! [`Scopes::new`] walks a file once and records what every name in it refers to, under
//! the rules Python's compiler applies. A name bound anywhere in a function, by an
//! assignment, `for`, `with`, `except`, `import`, `def`, `class`, `del`, a pattern or a
//! parameter, is local to the whole function unless `global` or `nonlocal` says otherwise.
//! A name a function does not bind refers to the nearest enclosing function that does, then
//! to the module, then to the builtins. A class body is a scope too, but the functions
//! inside it do not see its names. Lambdas and comprehensions are scopes of their own: the
//! first iterable of a comprehension is evaluated outside it, and `:=` inside it binds in
//! the enclosing scope. Type parameters and the values of `type` statements live in
//! annotation scopes, which do see the names of an enclosing class.
//!
//! Resolution is static, as in `CPython`: a [`Variable`] is a name in a scope, with all
//! the places that bind it, whatever order they run in.
//!
//! Names are compared as written. Python also takes names that are equal after NFKC
//! normalization as one, and prefixes private names such as `__x` in a class with the
//! class name; this matters only for code that writes both forms of the same name.
//!
//! Only one file is seen. A name the file binds nowhere refers to a builtin if Python has
//! one of that name, unless the module has a star import, which could bind any name; else
//! it resolves to [`Target::Unknown`].

use std::rc::Rc;
use tx0_syntax::{FastMap, Names, ScopeTable};

use tx0_python::kind::{
    ANN_ASSIGN_STMT, ARG_LIST, ARROW, AS_KW, AS_PATTERN, ASSIGN_STMT, AUG_ASSIGN_STMT, BLOCK,
    CAPTURE_PATTERN, CLASS_DEF, CLASS_PATTERN, COLON, COMP_FOR, DEL_STMT, DICT_COMP, DOTTED_NAME,
    DOUBLE_STAR_PARAM, DOUBLE_STAR_PATTERN, EQ, EXCEPT_CLAUSE, FOR_STMT, FUNCTION_DEF, GENERATOR_EXPR,
    GLOBAL_STMT, IDENT, IMPORT_ALIAS, IMPORT_FROM_STMT, IMPORT_STMT, LAMBDA_EXPR, LIST_COMP, LIST_EXPR, NAME,
    NAMED_EXPR, NONLOCAL_STMT, PARAM, PARAMETERS, PAREN_EXPR, SET_COMP, STAR, STAR_PARAM, STAR_PATTERN,
    STARRED_EXPR, TUPLE_EXPR, TYPE_ALIAS_STMT, TYPE_PARAM, TYPE_PARAMS, VALUE_PATTERN, WITH_ITEM,
};
use tx0_rule::Context;
use tx0_syntax::{Element, NodeId, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, TokenId};

/// The names of the `builtins` module, without the constants that are keywords and the
/// attributes of the module itself, sorted.
const BUILTINS: [&str; 150] = [
    "ArithmeticError",
    "AssertionError",
    "AttributeError",
    "BaseException",
    "BaseExceptionGroup",
    "BlockingIOError",
    "BrokenPipeError",
    "BufferError",
    "BytesWarning",
    "ChildProcessError",
    "ConnectionAbortedError",
    "ConnectionError",
    "ConnectionRefusedError",
    "ConnectionResetError",
    "DeprecationWarning",
    "EOFError",
    "Ellipsis",
    "EncodingWarning",
    "EnvironmentError",
    "Exception",
    "ExceptionGroup",
    "FileExistsError",
    "FileNotFoundError",
    "FloatingPointError",
    "FutureWarning",
    "GeneratorExit",
    "IOError",
    "ImportError",
    "ImportWarning",
    "IndentationError",
    "IndexError",
    "InterruptedError",
    "IsADirectoryError",
    "KeyError",
    "KeyboardInterrupt",
    "LookupError",
    "MemoryError",
    "ModuleNotFoundError",
    "NameError",
    "NotADirectoryError",
    "NotImplemented",
    "NotImplementedError",
    "OSError",
    "OverflowError",
    "PendingDeprecationWarning",
    "PermissionError",
    "ProcessLookupError",
    "PythonFinalizationError",
    "RecursionError",
    "ReferenceError",
    "ResourceWarning",
    "RuntimeError",
    "RuntimeWarning",
    "StopAsyncIteration",
    "StopIteration",
    "SyntaxError",
    "SyntaxWarning",
    "SystemError",
    "SystemExit",
    "TabError",
    "TimeoutError",
    "TypeError",
    "UnboundLocalError",
    "UnicodeDecodeError",
    "UnicodeEncodeError",
    "UnicodeError",
    "UnicodeTranslateError",
    "UnicodeWarning",
    "UserWarning",
    "ValueError",
    "Warning",
    "ZeroDivisionError",
    "__build_class__",
    "__debug__",
    "__import__",
    "abs",
    "aiter",
    "all",
    "anext",
    "any",
    "ascii",
    "bin",
    "bool",
    "breakpoint",
    "bytearray",
    "bytes",
    "callable",
    "chr",
    "classmethod",
    "compile",
    "complex",
    "copyright",
    "credits",
    "delattr",
    "dict",
    "dir",
    "divmod",
    "enumerate",
    "eval",
    "exec",
    "exit",
    "filter",
    "float",
    "format",
    "frozenset",
    "getattr",
    "globals",
    "hasattr",
    "hash",
    "help",
    "hex",
    "id",
    "input",
    "int",
    "isinstance",
    "issubclass",
    "iter",
    "len",
    "license",
    "list",
    "locals",
    "map",
    "max",
    "memoryview",
    "min",
    "next",
    "object",
    "oct",
    "open",
    "ord",
    "pow",
    "print",
    "property",
    "quit",
    "range",
    "repr",
    "reversed",
    "round",
    "set",
    "setattr",
    "slice",
    "sorted",
    "staticmethod",
    "str",
    "sum",
    "super",
    "tuple",
    "type",
    "vars",
    "zip",
];

/// Whether a name is one of the `builtins` module.
#[must_use]
pub fn is_builtin(name: &[u8]) -> bool {
    BUILTINS.binary_search_by(|b| b.as_bytes().cmp(name)).is_ok()
}

/// What a name refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target<'a> {
    /// A variable bound in this file.
    Variable(Variable<'a>),
    /// A name of the `builtins` module, such as `len` or `ValueError`.
    Builtin(&'static str),
    /// Bound nowhere in this file, possibly by a star import, or not a name at all, such as
    /// the attribute in `x.attr`.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScopeKind {
    Module,
    Class,
    /// A function defined with `def`.
    Function,
    Lambda,
    /// A list, set or dict comprehension, or a generator expression.
    Comprehension,
    /// The scope of type parameters, and of the value of a `type` statement.
    Annotation,
}

/// A scope of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope<'a> {
    pub kind: ScopeKind,
    /// The `MODULE`, `CLASS_DEF`, `FUNCTION_DEF`, `LAMBDA_EXPR` or comprehension, or for an
    /// annotation scope the definition or `TYPE_ALIAS_STMT` it belongs to.
    pub node: SyntaxNode<'a>,
    id: u32,
}

/// A name in a scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Variable<'a> {
    pub scope: Scope<'a>,
    pub name: &'a [u8],
    id: u32,
}

/// A place that binds a variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding<'a> {
    pub kind: BindingKind,
    /// The bound identifier.
    pub name: SyntaxToken<'a>,
    /// What binds it: the statement, definition, parameter, `IMPORT_ALIAS`, `WITH_ITEM`,
    /// `EXCEPT_CLAUSE`, `COMP_FOR`, `NAMED_EXPR`, pattern or `TYPE_PARAM`.
    pub node: SyntaxNode<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingKind {
    Import,
    Function,
    Class,
    Parameter,
    /// An assignment of any form, including `:=`.
    Assignment,
    /// The target of a `for` statement or of a comprehension.
    Loop,
    With,
    Except,
    Pattern,
    Delete,
    TypeParam,
    TypeAlias,
}

/// What the names of one file refer to. See the [module documentation](self).
#[derive(Debug)]
pub struct Scopes<'a> {
    tree: &'a SyntaxTree,
    data: Rc<Resolution>,
}

/// What the names of a file refer to, by node and token ids, so that it can be kept apart
/// from the tree and shared between rules.
#[derive(Debug, Default)]
pub struct Resolution {
    /// The module first.
    scopes: Vec<ScopeRecord>,
    /// The subtrees in which names are evaluated in a scope, by their first node. Regions
    /// nest, and the module's covers the whole tree.
    regions: Vec<Region>,
    vars: Vec<VarRecord>,
    /// Sorted by variable, and in text order for each.
    bindings: Vec<BindingRecord>,
    /// The identifier tokens that refer to something, sorted by token.
    refs: Vec<(TokenId, Ref)>,
    /// How many identifiers refer to each variable without binding it.
    reads: Vec<u32>,
    /// The identifiers that are used but refer to nothing, sorted.
    unknown: Vec<TokenId>,
}

#[derive(Clone, Copy, Debug)]
struct ScopeRecord {
    kind: ScopeKind,
    node: NodeId,
    parent: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
struct Region {
    start: u32,
    end: u32,
    scope: u32,
    parent: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
struct VarRecord {
    scope: u32,
    /// The first identifier that binds it.
    name: TokenId,
}

#[derive(Clone, Copy, Debug)]
struct BindingRecord {
    var: u32,
    kind: BindingKind,
    name: TokenId,
    node: NodeId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ref {
    Var(u32),
    Builtin(&'static str),
}

impl<'a> Scopes<'a> {
    /// Resolves every name of a file.
    #[must_use]
    pub fn new(tree: &'a SyntaxTree) -> Self {
        Self { tree, data: Rc::new(Collector::new(tree).run()) }
    }

    /// The names of the file a rule is checking, resolved once for all rules that ask.
    #[must_use]
    pub fn of(cx: &Context<'a>) -> Self {
        Self { tree: cx.tree(), data: cx.shared(|tree| Collector::new(tree).run()) }
    }

    /// What a `NAME` node refers to.
    #[must_use]
    pub fn resolve(&self, name: SyntaxNode<'_>) -> Target<'a> {
        match name.first_token() {
            Some(ident) if name.kind() == NAME => self.resolve_token(ident),
            _ => Target::Unknown,
        }
    }

    /// What an identifier refers to: the identifier of a `NAME`, or one that a definition,
    /// parameter, import, `except` clause, pattern, `global` or `nonlocal` statement binds
    /// or declares.
    #[must_use]
    pub fn resolve_token(&self, ident: SyntaxToken<'_>) -> Target<'a> {
        let refs = &self.data.refs;
        let Ok(index) = refs.binary_search_by_key(&ident.id(), |&(token, _)| token) else {
            return Target::Unknown;
        };
        match refs[index].1 {
            Ref::Var(var) => Target::Variable(self.variable(var)),
            Ref::Builtin(name) => Target::Builtin(name),
        }
    }

    /// The builtin that an expression names, if it is a `NAME` that refers to one.
    #[must_use]
    pub fn builtin(&self, expr: SyntaxNode<'_>) -> Option<&'static str> {
        match self.resolve(expr) {
            Target::Builtin(name) => Some(name),
            _ => None,
        }
    }

    /// Every variable of the file.
    pub fn variables(&self) -> impl Iterator<Item = Variable<'a>> + '_ {
        (0..index_u32(self.data.vars.len())).map(|id| self.variable(id))
    }

    /// The places that bind a variable, in text order.
    pub fn bindings(&self, var: Variable<'_>) -> impl Iterator<Item = Binding<'a>> + '_ {
        let bindings = &self.data.bindings;
        let start = bindings.partition_point(|b| b.var < var.id);
        bindings[start..].iter().take_while(move |b| b.var == var.id).map(|b| Binding {
            kind: b.kind,
            name: self.tree.token(b.name),
            node: self.tree.node(b.node),
        })
    }

    /// Every identifier that refers to a variable, bindings included, in text order.
    pub fn references(&self, var: Variable<'_>) -> impl Iterator<Item = SyntaxToken<'a>> + '_ {
        self.data
            .refs
            .iter()
            .filter(move |&&(_, r)| r == Ref::Var(var.id))
            .map(|&(token, _)| self.tree.token(token))
    }

    /// The identifiers that are used but refer to nothing this file binds and no builtin,
    /// in text order. In a module with a star import, names that are not builtins are
    /// among them too.
    pub fn unresolved(&self) -> impl Iterator<Item = SyntaxToken<'a>> + '_ {
        self.data.unknown.iter().map(|&token| self.tree.token(token))
    }

    /// How many identifiers refer to a variable without binding it: its uses, and the
    /// names in `global` and `nonlocal` statements.
    #[must_use]
    pub fn reads(&self, var: Variable<'_>) -> usize {
        self.data.reads[var.id as usize] as usize
    }

    /// The scope in which an expression or statement is evaluated. The parameters and
    /// decorators of a function belong to the scope around it, its body to its own.
    #[must_use]
    pub fn scope_of(&self, node: SyntaxNode<'_>) -> Scope<'a> {
        let regions = &self.data.regions;
        let id = node.id().0;
        let mut index = regions.partition_point(|r| r.start <= id).saturating_sub(1);
        loop {
            let region = regions[index];
            match region.parent {
                Some(parent) if id >= region.end => index = parent as usize,
                _ => return self.scope(region.scope),
            }
        }
    }

    /// The scope that encloses a scope.
    #[must_use]
    pub fn parent(&self, scope: Scope<'_>) -> Option<Scope<'a>> {
        self.data.scopes[scope.id as usize].parent.map(|id| self.scope(id))
    }

    fn scope(&self, id: u32) -> Scope<'a> {
        let record = self.data.scopes[id as usize];
        Scope { kind: record.kind, node: self.tree.node(record.node), id }
    }

    fn variable(&self, id: u32) -> Variable<'a> {
        let record = self.data.vars[id as usize];
        Variable { scope: self.scope(record.scope), name: self.tree.token(record.name).text(), id }
    }
}

/// A name bound in a scope, before variables are known.
struct Bound<'a> {
    scope: u32,
    name: SyntaxToken<'a>,
    kind: BindingKind,
    node: NodeId,
}

/// The names a scope declares `global` or `nonlocal`.
#[derive(Default)]
struct Declared<'a> {
    globals: Vec<&'a [u8]>,
    nonlocals: Vec<&'a [u8]>,
}

/// Walks the tree in preorder, opening scopes and noting what each binds and where each
/// name is evaluated; then resolves the names. Preorder is the order of the node array,
/// so the walk needs no stack of its own beyond the regions it is in.
struct Collector<'a> {
    tree: &'a SyntaxTree,
    scopes: Vec<ScopeRecord>,
    declared: Vec<Declared<'a>>,
    regions: Vec<Region>,
    /// The scope of each region yet to be entered, by its first node.
    starts: FastMap<u32, u32>,
    bound: Vec<Bound<'a>>,
    /// Every identifier to resolve, with the scope it is evaluated in.
    uses: Vec<(SyntaxToken<'a>, u32)>,
    star_import: bool,
}

impl<'a> Collector<'a> {
    fn new(tree: &'a SyntaxTree) -> Self {
        Self {
            tree,
            scopes: Vec::new(),
            declared: Vec::new(),
            regions: Vec::new(),
            starts: FastMap::default(),
            bound: Vec::new(),
            uses: Vec::new(),
            star_import: false,
        }
    }

    fn run(mut self) -> Resolution {
        let root = self.tree.root();
        let module = self.open(ScopeKind::Module, root, None);
        self.regions.push(Region { start: 0, end: self.end(root), scope: module, parent: None });
        let mut open = vec![0];
        for node in root.descendants().skip(1) {
            let id = node.id().0;
            while open.len() > 1 && self.regions[open[open.len() - 1] as usize].end <= id {
                open.pop();
            }
            let parent = open[open.len() - 1];
            if let Some(scope) = self.starts.remove(&id) {
                open.push(index_u32(self.regions.len()));
                self.regions.push(Region { start: id, end: self.end(node), scope, parent: Some(parent) });
            }
            let scope = self.regions[open[open.len() - 1] as usize].scope;
            self.visit(node, scope);
        }
        self.resolve()
    }

    fn end(&self, node: SyntaxNode<'_>) -> u32 {
        self.tree.nodes()[node.id().index()].subtree_end
    }

    fn open(&mut self, kind: ScopeKind, node: SyntaxNode<'a>, parent: Option<u32>) -> u32 {
        self.scopes.push(ScopeRecord { kind, node: node.id(), parent });
        self.declared.push(Declared::default());
        index_u32(self.scopes.len() - 1)
    }

    /// Makes the subtree of `node` a region of `scope`.
    fn region(&mut self, node: Option<SyntaxNode<'a>>, scope: u32) {
        if let Some(node) = node {
            self.starts.insert(node.id().0, scope);
        }
    }

    fn visit(&mut self, node: SyntaxNode<'a>, scope: u32) {
        let kind = node.kind();
        match kind {
            k if k == NAME => self.name(node, scope),
            k if k == FUNCTION_DEF => self.function(node, scope),
            k if k == LAMBDA_EXPR => {
                let inner = self.open(ScopeKind::Lambda, node, Some(scope));
                if let Some(params) = node.child(PARAMETERS) {
                    self.parameters(params, inner, None);
                }
                self.region(after(node, COLON), inner);
            }
            k if k == CLASS_DEF => self.class(node, scope),
            k if k == TYPE_ALIAS_STMT => {
                // `type` is the first identifier, the alias the second.
                if let Some(name) = node.child_tokens().filter(|t| t.kind() == IDENT).nth(1) {
                    self.declare(scope, name, BindingKind::TypeAlias, node);
                }
                let inner = self.open(ScopeKind::Annotation, node, Some(scope));
                self.type_params(node, inner);
                self.region(after(node, EQ), inner);
            }
            k if [LIST_COMP, SET_COMP, DICT_COMP, GENERATOR_EXPR].contains(&k) => {
                self.comprehension(node, scope);
            }
            k if k == ASSIGN_STMT => {
                let parts: Vec<SyntaxNode<'a>> =
                    node.children().filter(|n| n.kind() != SyntaxKind::ERROR).collect();
                for target in parts.iter().take(parts.len().saturating_sub(1)) {
                    self.targets(*target, scope, BindingKind::Assignment, node);
                }
            }
            k if k == AUG_ASSIGN_STMT => {
                if let Some(target) = node.first_child() {
                    self.targets(target, scope, BindingKind::Assignment, node);
                }
            }
            // `x: int` binds `x` without assigning it, but `(x): int` binds nothing.
            k if k == ANN_ASSIGN_STMT => {
                let target =
                    node.first_child().filter(|t| t.kind() == NAME || node.child_token(EQ).is_some());
                if let Some(target) = target {
                    self.targets(target, scope, BindingKind::Assignment, node);
                }
            }
            k if k == FOR_STMT => {
                if let Some(target) = node.first_child() {
                    self.targets(target, scope, BindingKind::Loop, node);
                }
            }
            k if k == WITH_ITEM => {
                if let Some(target) = after(node, AS_KW) {
                    self.targets(target, scope, BindingKind::With, node);
                }
            }
            k if k == DEL_STMT => {
                for target in node.children() {
                    self.targets(target, scope, BindingKind::Delete, node);
                }
            }
            k if k == EXCEPT_CLAUSE => {
                if let Some(name) = node.child_token(IDENT) {
                    self.declare(scope, name, BindingKind::Except, node);
                }
            }
            k if k == IMPORT_STMT || k == IMPORT_FROM_STMT => {
                self.star_import |= k == IMPORT_FROM_STMT && node.child_token(STAR).is_some();
                for alias in node.children().filter(|n| n.kind() == IMPORT_ALIAS) {
                    // The name after `as`, the imported name, or the first part of a module path.
                    let own = alias.child_tokens().filter(|t| t.kind() == IDENT).last();
                    let name = own.or_else(|| alias.child(DOTTED_NAME).and_then(SyntaxNode::first_token));
                    if let Some(name) = name {
                        self.declare(scope, name, BindingKind::Import, alias);
                    }
                }
            }
            k if k == GLOBAL_STMT || k == NONLOCAL_STMT => {
                for name in node.child_tokens().filter(|t| t.kind() == IDENT) {
                    let declared = &mut self.declared[scope as usize];
                    let list = if k == GLOBAL_STMT { &mut declared.globals } else { &mut declared.nonlocals };
                    list.push(name.text());
                    self.uses.push((name, scope));
                }
            }
            k if [CAPTURE_PATTERN, STAR_PATTERN, DOUBLE_STAR_PATTERN, AS_PATTERN].contains(&k) => {
                if let Some(name) = node.child_token(IDENT).filter(|t| t.text() != b"_") {
                    self.declare(scope, name, BindingKind::Pattern, node);
                }
            }
            k if k == VALUE_PATTERN => {
                if let Some(name) = node.child_token(IDENT) {
                    self.uses.push((name, scope));
                }
            }
            k if k == CLASS_PATTERN => {
                if let Some(name) = node.child(DOTTED_NAME).and_then(SyntaxNode::first_token) {
                    self.uses.push((name, scope));
                }
            }
            _ => {}
        }
    }

    /// A name, which the target of `:=` binds in the nearest scope that is not a
    /// comprehension.
    fn name(&mut self, name: SyntaxNode<'a>, mut scope: u32) {
        let Some(ident) = name.first_token() else { return };
        if let Some(walrus) =
            name.parent().filter(|p| p.kind() == NAMED_EXPR && p.first_child() == Some(name))
        {
            while self.scopes[scope as usize].kind == ScopeKind::Comprehension {
                scope = self.scopes[scope as usize].parent.unwrap_or(0);
            }
            self.bound.push(Bound { scope, name: ident, kind: BindingKind::Assignment, node: walrus.id() });
        }
        self.uses.push((ident, scope));
    }

    /// `def`: the name is bound around the function, the parameters inside it. Decorators
    /// and defaults are evaluated around it, and so are annotations, unless the function
    /// has type parameters, whose scope then holds the annotations and encloses the body.
    fn function(&mut self, function: SyntaxNode<'a>, scope: u32) {
        if let Some(name) = function.child_token(IDENT) {
            self.declare(scope, name, BindingKind::Function, function);
        }
        let annotations = function.child(TYPE_PARAMS).map(|_| {
            let inner = self.open(ScopeKind::Annotation, function, Some(scope));
            self.type_params(function, inner);
            inner
        });
        let inner = self.open(ScopeKind::Function, function, Some(annotations.unwrap_or(scope)));
        if let Some(params) = function.child(PARAMETERS) {
            self.parameters(params, inner, annotations);
        }
        if let Some(annotations) = annotations {
            self.region(after(function, ARROW), annotations);
        }
        self.region(function.child(BLOCK), inner);
    }

    fn class(&mut self, class: SyntaxNode<'a>, scope: u32) {
        if let Some(name) = class.child_token(IDENT) {
            self.declare(scope, name, BindingKind::Class, class);
        }
        let mut outer = scope;
        if class.child(TYPE_PARAMS).is_some() {
            outer = self.open(ScopeKind::Annotation, class, Some(scope));
            self.type_params(class, outer);
            self.region(class.child(ARG_LIST), outer);
        }
        let inner = self.open(ScopeKind::Class, class, Some(outer));
        self.region(class.child(BLOCK), inner);
    }

    /// Declares the type parameters of `owner` in `scope`, which also holds their bounds.
    fn type_params(&mut self, owner: SyntaxNode<'a>, scope: u32) {
        let Some(params) = owner.child(TYPE_PARAMS) else { return };
        self.region(Some(params), scope);
        for param in params.children().filter(|n| n.kind() == TYPE_PARAM) {
            if let Some(name) = param.child_token(IDENT) {
                self.declare(scope, name, BindingKind::TypeParam, param);
            }
        }
    }

    /// Declares parameters in `scope`, and makes their annotations regions of
    /// `annotations` if given.
    fn parameters(&mut self, params: SyntaxNode<'a>, scope: u32, annotations: Option<u32>) {
        for param in params.children().filter(|n| [PARAM, STAR_PARAM, DOUBLE_STAR_PARAM].contains(&n.kind()))
        {
            if let Some(name) = param.child_token(IDENT) {
                self.declare(scope, name, BindingKind::Parameter, param);
            }
            if let Some(annotations) = annotations {
                self.region(after(param, COLON), annotations);
            }
        }
    }

    /// A comprehension is a scope that binds the targets of its `for` clauses. All of it
    /// is evaluated inside, except the iterable of the first clause.
    fn comprehension(&mut self, comprehension: SyntaxNode<'a>, scope: u32) {
        let inner = self.open(ScopeKind::Comprehension, comprehension, Some(scope));
        let mut first = true;
        for part in comprehension.children() {
            if part.kind() != COMP_FOR {
                self.region(Some(part), inner);
                continue;
            }
            let target = part.first_child();
            if let Some(target) = target {
                self.targets(target, inner, BindingKind::Loop, part);
            }
            self.region(if first { target } else { Some(part) }, inner);
            first = false;
        }
    }

    /// Binds the names an assignment target binds: a name, or the names in a tuple, list or
    /// starred target. Attributes and subscripts bind nothing.
    fn targets(&mut self, target: SyntaxNode<'a>, scope: u32, kind: BindingKind, node: SyntaxNode<'a>) {
        let mut stack = vec![target];
        while let Some(target) = stack.pop() {
            match target.kind() {
                k if k == NAME => {
                    if let Some(name) = target.first_token() {
                        self.bound.push(Bound { scope, name, kind, node: node.id() });
                    }
                }
                k if [TUPLE_EXPR, LIST_EXPR, PAREN_EXPR, STARRED_EXPR].contains(&k) => {
                    stack.extend(target.children());
                }
                _ => {}
            }
        }
    }

    /// Binds an identifier that is not a `NAME`, and resolves it as one.
    fn declare(&mut self, scope: u32, name: SyntaxToken<'a>, kind: BindingKind, node: SyntaxNode<'a>) {
        self.bound.push(Bound { scope, name, kind, node: node.id() });
        self.uses.push((name, scope));
    }

    fn resolve(self) -> Resolution {
        // Names are numbered once; a lookup then scans the short list of scopes that declare
        // a name instead of hashing its text at every scope.
        let mut names = Names::new();
        let mut vars = ScopeTable::default();
        let mut records = Vec::new();
        let mut bindings = Vec::new();
        let mut nonlocal = Vec::new();
        for bound in &self.bound {
            let name = bound.name.text();
            let declared = &self.declared[bound.scope as usize];
            let owner = if declared.globals.contains(&name) {
                0
            } else if declared.nonlocals.contains(&name) {
                nonlocal.push(bound);
                continue;
            } else {
                bound.scope
            };
            let id = names.intern(name);
            let var = vars.find(owner, id).unwrap_or_else(|| {
                records.push(VarRecord { scope: owner, name: bound.name.id() });
                let var = index_u32(records.len() - 1);
                vars.add(owner, id, var);
                var
            });
            bindings.push(BindingRecord { var, kind: bound.kind, name: bound.name.id(), node: bound.node });
        }
        for bound in nonlocal {
            if let Some(Ref::Var(var)) = self.lookup(&vars, &names, bound.scope, bound.name.text()) {
                bindings.push(BindingRecord {
                    var,
                    kind: bound.kind,
                    name: bound.name.id(),
                    node: bound.node,
                });
            }
        }
        bindings.sort_by_key(|b| (b.var, b.name));
        let mut unknown = Vec::new();
        let mut refs: Vec<(TokenId, Ref)> = self
            .uses
            .iter()
            .filter_map(|&(ident, scope)| {
                if let Some(found) = self.lookup(&vars, &names, scope, ident.text()) {
                    Some((ident.id(), found))
                } else {
                    unknown.push(ident.id());
                    None
                }
            })
            .collect();
        unknown.sort_unstable();
        unknown.dedup();
        refs.sort_by_key(|&(token, _)| token);
        refs.dedup_by_key(|&mut (token, _)| token);
        let mut bound_names: Vec<TokenId> = bindings.iter().map(|b| b.name).collect();
        bound_names.sort_unstable();
        let mut reads = vec![0; records.len()];
        for &(token, target) in &refs {
            if let Ref::Var(var) = target
                && bound_names.binary_search(&token).is_err()
            {
                reads[var as usize] += 1;
            }
        }
        Resolution {
            scopes: self.scopes,
            regions: self.regions,
            vars: records,
            bindings,
            refs,
            reads,
            unknown,
        }
    }

    /// What `name` refers to when evaluated in `scope`.
    fn lookup(&self, vars: &ScopeTable, names: &Names<'a>, scope: u32, name: &'a [u8]) -> Option<Ref> {
        let number = names.get(name);
        let start = &self.scopes[scope as usize];
        // An annotation scope sees the names of the class it is in; nothing else inside a
        // class does, except the class body itself.
        let visible_class = if start.kind == ScopeKind::Annotation { start.parent } else { None };
        let mut current = Some(scope);
        while let Some(id) = current {
            let record = &self.scopes[id as usize];
            current = record.parent;
            if record.kind == ScopeKind::Class && id != scope && Some(id) != visible_class {
                continue;
            }
            let declared = &self.declared[id as usize];
            if declared.globals.contains(&name) {
                break;
            }
            if declared.nonlocals.contains(&name) {
                continue;
            }
            if let Some(var) = number.and_then(|n| vars.find(id, n)) {
                return Some(Ref::Var(var));
            }
        }
        if let Some(var) = number.and_then(|n| vars.find(0, n)) {
            return Some(Ref::Var(var));
        }
        let builtin = BUILTINS.binary_search_by(|b| b.as_bytes().cmp(name)).ok()?;
        (!self.star_import).then_some(Ref::Builtin(BUILTINS[builtin]))
    }
}

/// The node right after the first token of `kind` among the children of `node`.
fn after(node: SyntaxNode<'_>, kind: SyntaxKind) -> Option<SyntaxNode<'_>> {
    let mut elements = node.elements().skip_while(|e| !matches!(e, Element::Token(t) if t.kind() == kind));
    elements.next()?;
    elements.next()?.into_node()
}

fn index_u32(index: usize) -> u32 {
    u32::try_from(index).expect("a syntax tree has fewer than 2^32 nodes")
}

/// Whether a name is one of the `builtins` module, as [`Target::Builtin`] resolves them.
#[must_use]
pub fn is_builtin_name(name: &str) -> bool {
    BUILTINS.binary_search(&name).is_ok()
}
