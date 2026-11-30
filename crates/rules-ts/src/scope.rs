//! Name resolution within one JavaScript or TypeScript file.
//!
//! [`Scopes::new`] walks a file once and records what every name in it refers to, under
//! the scoping rules of ECMAScript and TypeScript:
//!
//! - `var` declarations belong to the nearest function, class static block, namespace or
//!   the file, wherever in it they are written.
//! - `let`, `const`, `using` and `class` declarations belong to the block they are written
//!   in, including the implicit blocks of `for` heads and `switch` bodies. They are
//!   visible in the whole block, but cannot be used before their declaration has run: see
//!   [`Scopes::before_initialization`].
//! - Function declarations belong to the block they are written in and are initialized
//!   when it is entered, so they can be used before them. Functions declared in blocks are
//!   scoped as in strict code; the extension of sloppy scripts that also makes them visible
//!   outside the block is not modelled.
//! - Parameters, including names bound by destructuring and those of default values,
//!   belong to the function. The name of a function or class expression is visible only
//!   inside it, and a parameter or variable of the same name hides it.
//! - The parameter of a `catch` clause belongs to the clause.
//! - Imports bind the local name, `alias` in `import { name as alias }`.
//! - TypeScript keeps types apart from values: an interface, a type alias, a type
//!   parameter or a type-only import is a type, a class, enum, namespace or plain import
//!   is both. A name in a type annotation is looked up among types, and one in an
//!   expression among values, so `type T` never hides a variable `T`.
//! - Labels have a namespace of their own and are not resolved.
//!
//! Only one file is seen. A name the file does not declare refers to a global variable,
//! which another script or the environment provides: [`Target::Global`] for the well-known
//! ones such as `undefined`, `NaN`, `Promise` or `globalThis`, and [`Target::Unknown`] for
//! others. Inside a `with` statement any name can be a property of its object, so names
//! there resolve to [`Target::Unknown`]; so does any name that is not a variable, such as
//! a property name. A direct `eval` can add variables to a sloppy function, which is not
//! modelled.

use std::rc::Rc;

use tx0_rule::Context;
use tx0_syntax::{Element, NameId, Names, NodeId, ScopeTable, SyntaxNode, SyntaxToken, SyntaxTree, TokenId};
use tx0_ts::kind::{
    ARRAY_EXPR, ARRAY_PATTERN, ARROW_FUNCTION, AS_EXPR, AS_KW, ASSIGN_EXPR, AWAIT_KW, BINDING_ELEMENT, BLOCK,
    BREAK_STMT, CALL_SIGNATURE, CASE_CLAUSE, CATCH_CLAUSE, CLASS_BODY, CLASS_DECL, CLASS_EXPR,
    CONDITIONAL_TYPE, CONST_KW, CONSTRUCT_SIGNATURE, CONSTRUCTOR, CONSTRUCTOR_TYPE, CONTINUE_STMT,
    DECLARATOR, DEFAULT_CLAUSE, ENTITY_NAME, ENUM_DECL, ENUM_MEMBER, EQ, EXPORT_DECL, EXPORT_SPECIFIER,
    EXTENDS_CLAUSE, FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, FROM_KW, FUNCTION_DECL, FUNCTION_EXPR, FUNCTION_TYPE,
    GET_ACCESSOR, HERITAGE_TYPE, IDENT, IMPLEMENTS_CLAUSE, IMPORT_CLAUSE, IMPORT_DECL, IMPORT_EQUALS_DECL,
    IMPORT_SPECIFIER, INTERFACE_DECL, JSX_CLOSING_ELEMENT, JSX_MEMBER_NAME, JSX_OPENING_ELEMENT,
    JSX_SELF_CLOSING_ELEMENT, LET_KW, LT, MAPPED_TYPE, MEMBER_EXPR, METHOD, METHOD_SIGNATURE, MINUS2,
    MODULE_BLOCK, MODULE_DECL, NAME, NAME_REF, NAMESPACE_IMPORT, NON_NULL_EXPR, OBJECT_EXPR, OBJECT_PATTERN,
    PARAM, PARAM_LIST, PAREN_EXPR, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, PROPERTY, SATISFIES_EXPR, SET_ACCESSOR,
    SHORTHAND_PROPERTY, SLASH, SPREAD_ELEMENT, STATIC_BLOCK, SWITCH_STMT, THIS_KW, TYPE_ALIAS_DECL,
    TYPE_ANNOTATION, TYPE_ASSERTION, TYPE_KW, TYPE_PARAM, TYPE_PARAMS, TYPE_QUERY, TYPE_REF, USING_KW,
    VAR_DECL, VAR_KW, WITH_STMT,
};

/// Global variables that every JavaScript environment, or one of the common ones, provides,
/// sorted.
const GLOBALS: [&str; 70] = [
    "AggregateError",
    "Array",
    "ArrayBuffer",
    "Atomics",
    "BigInt",
    "BigInt64Array",
    "BigUint64Array",
    "Boolean",
    "DataView",
    "Date",
    "Error",
    "EvalError",
    "FinalizationRegistry",
    "Float32Array",
    "Float64Array",
    "Function",
    "Infinity",
    "Int16Array",
    "Int32Array",
    "Int8Array",
    "Intl",
    "Iterator",
    "JSON",
    "Map",
    "Math",
    "NaN",
    "Number",
    "Object",
    "Promise",
    "Proxy",
    "RangeError",
    "ReferenceError",
    "Reflect",
    "RegExp",
    "Set",
    "SharedArrayBuffer",
    "String",
    "Symbol",
    "SyntaxError",
    "TypeError",
    "URIError",
    "Uint16Array",
    "Uint32Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "WeakMap",
    "WeakRef",
    "WeakSet",
    "clearInterval",
    "clearTimeout",
    "console",
    "decodeURI",
    "decodeURIComponent",
    "document",
    "encodeURI",
    "encodeURIComponent",
    "escape",
    "eval",
    "globalThis",
    "isFinite",
    "isNaN",
    "parseFloat",
    "parseInt",
    "process",
    "queueMicrotask",
    "setInterval",
    "setTimeout",
    "structuredClone",
    "undefined",
    "unescape",
];

/// What a name refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target<'a> {
    /// A variable, function, class, parameter, import or type declared in this file.
    Variable(Variable<'a>),
    /// A well-known global variable, such as `undefined`, `NaN` or `Promise`, that the
    /// file does not declare.
    Global(&'static str),
    /// A global variable that is not well known, a name inside a `with` statement, or not a
    /// variable at all, such as a property name or a label.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScopeKind {
    /// The whole file.
    File,
    /// A function, method, accessor, constructor or arrow function, with its parameters, or
    /// a class static block.
    Function,
    /// A block, the head and body of a `for` statement, the body of a `switch`, or a
    /// `catch` clause.
    Block,
    /// A class, which holds the name of a class expression and the type parameters.
    Class,
    /// The body of a TypeScript namespace.
    Namespace,
    /// The members of an enum.
    Enum,
    /// The type parameters of an interface, type alias or type, or the names an `infer`
    /// binds in a conditional type.
    Type,
}

impl ScopeKind {
    /// Whether `var` declarations inside belong to this scope.
    #[must_use]
    pub fn holds_var(self) -> bool {
        matches!(self, Self::File | Self::Function | Self::Namespace)
    }
}

/// A scope of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope<'a> {
    pub kind: ScopeKind,
    /// The node that opens the scope: the `SOURCE_FILE`, the function, `STATIC_BLOCK`,
    /// `BLOCK`, `for` statement, `SWITCH_STMT`, `CATCH_CLAUSE`, class, `MODULE_DECL`,
    /// `ENUM_DECL`, or the declaration or type with type parameters.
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

/// A place that declares a variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding<'a> {
    pub kind: BindingKind,
    /// The declared identifier.
    pub name: SyntaxToken<'a>,
    /// What declares it: the `DECLARATOR` of a variable or `catch` parameter, the `PARAM`,
    /// the arrow function of a parameter without parentheses, the function, class,
    /// interface, type alias, enum, `ENUM_MEMBER`, `MODULE_DECL` or `TYPE_PARAM`, or the
    /// `IMPORT_CLAUSE`, `NAMESPACE_IMPORT`, `IMPORT_SPECIFIER` or `IMPORT_EQUALS_DECL`.
    pub node: SyntaxNode<'a>,
    /// For `let`, `const`, `using` and classes, where in the text the variable is
    /// initialized: before this offset it cannot be used. Other declarations are
    /// initialized when their scope is entered.
    pub initialized_at: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingKind {
    Var,
    Let,
    Const,
    /// `using` or `await using`.
    Using,
    Function,
    Class,
    Parameter,
    /// The parameter of a `catch` clause.
    Catch,
    Import,
    /// An `import type` or a specifier marked `type`.
    TypeImport,
    Enum,
    EnumMember,
    Namespace,
    Interface,
    TypeAlias,
    TypeParameter,
}

impl BindingKind {
    fn spaces(self) -> u8 {
        match self {
            Self::Class | Self::Import | Self::Enum | Self::Namespace => VALUE | TYPE,
            Self::TypeImport | Self::Interface | Self::TypeAlias | Self::TypeParameter => TYPE,
            _ => VALUE,
        }
    }
}

const VALUE: u8 = 1;
const TYPE: u8 = 2;

/// How a reference uses a variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Access {
    /// The identifier that declares it.
    Declaration,
    Read,
    /// The target of `=`, of a destructuring assignment or of a `for-in` or `for-of` head.
    Write,
    /// The target of a compound assignment such as `+=` or `??=`, or of `++` or `--`.
    ReadWrite,
}

impl Access {
    /// Whether the reference changes the variable.
    #[must_use]
    pub fn writes(self) -> bool {
        matches!(self, Self::Write | Self::ReadWrite)
    }
}

/// An identifier that refers to a variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reference<'a> {
    pub token: SyntaxToken<'a>,
    pub access: Access,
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
    /// The file first.
    scopes: Vec<ScopeRecord>,
    /// The subtrees in which names are evaluated in a scope, by their first node. Regions
    /// nest, and the file's covers the whole tree.
    regions: Vec<Region>,
    vars: Vec<VarRecord>,
    /// Sorted by variable, and in text order for each.
    bindings: Vec<BindingRecord>,
    /// The identifiers that refer to something, sorted by token.
    refs: Vec<RefRecord>,
    /// Indices into `refs` of the references to variables, sorted by variable and token.
    by_var: Vec<u32>,
    /// Variables sorted by scope and name.
    by_name: Vec<u32>,
    /// The node ranges of the bodies of `with` statements.
    with_bodies: Vec<(u32, u32)>,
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
    /// The first identifier that declares it.
    name: TokenId,
    /// The spaces of its declarations, values or types or both.
    spaces: u8,
}

#[derive(Clone, Copy, Debug)]
struct BindingRecord {
    var: u32,
    kind: BindingKind,
    name: TokenId,
    node: NodeId,
    initialized_at: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
struct RefRecord {
    token: TokenId,
    target: Ref,
    access: Access,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ref {
    Var(u32),
    Global(&'static str),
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

    /// The tree whose names these are.
    #[must_use]
    pub fn tree(&self) -> &'a SyntaxTree {
        self.tree
    }

    /// What a `NAME_REF` or `NAME` node refers to.
    #[must_use]
    pub fn resolve(&self, name: SyntaxNode<'_>) -> Target<'a> {
        match name.first_token() {
            Some(ident) if name.kind() == NAME_REF || name.kind() == NAME => self.resolve_token(ident),
            _ => Target::Unknown,
        }
    }

    /// What an identifier refers to: the identifier of a `NAME_REF` or of a declaration, a
    /// shorthand property, a local name in an export list, or the first name in a type
    /// reference.
    #[must_use]
    pub fn resolve_token(&self, ident: SyntaxToken<'_>) -> Target<'a> {
        match self.record(ident).map(|r| r.target) {
            Some(Ref::Var(var)) => Target::Variable(self.variable(var)),
            Some(Ref::Global(name)) => Target::Global(name),
            None => Target::Unknown,
        }
    }

    /// The well-known global that an expression names, if it is a `NAME_REF`, possibly in
    /// parentheses, that refers to one.
    #[must_use]
    pub fn global(&self, expr: SyntaxNode<'_>) -> Option<&'static str> {
        match self.resolve(crate::syntax::unparen(expr)) {
            Target::Global(name) => Some(name),
            _ => None,
        }
    }

    /// What the name `name` would refer to as a value if it were written at `node`.
    #[must_use]
    pub fn resolve_name_at(&self, node: SyntaxNode<'_>, name: &[u8]) -> Target<'a> {
        let id = node.id().0;
        if self.data.with_bodies.iter().any(|&(start, end)| (start..end).contains(&id)) {
            return Target::Unknown;
        }
        let data = &self.data;
        let mut scope = Some(self.scope_of(node).id);
        while let Some(current) = scope {
            let key =
                |v: &u32| (data.vars[*v as usize].scope, self.tree.token(data.vars[*v as usize].name).text());
            if let Ok(i) = data.by_name.binary_search_by(|v| key(v).cmp(&(current, name))) {
                let var = data.by_name[i];
                if data.vars[var as usize].spaces & VALUE != 0 {
                    return Target::Variable(self.variable(var));
                }
            }
            scope = data.scopes[current as usize].parent;
        }
        match GLOBALS.binary_search_by(|g| g.as_bytes().cmp(name)) {
            Ok(i) => Target::Global(GLOBALS[i]),
            Err(_) => Target::Unknown,
        }
    }

    /// How an identifier that refers to something uses it.
    #[must_use]
    pub fn access(&self, ident: SyntaxToken<'_>) -> Option<Access> {
        self.record(ident).map(|r| r.access)
    }

    fn record(&self, ident: SyntaxToken<'_>) -> Option<&RefRecord> {
        let refs = &self.data.refs;
        refs.binary_search_by_key(&ident.id(), |r| r.token).ok().map(|i| &refs[i])
    }

    /// Every variable of the file.
    pub fn variables(&self) -> impl Iterator<Item = Variable<'a>> + '_ {
        (0..index_u32(self.data.vars.len())).map(|id| self.variable(id))
    }

    /// The places that declare a variable, in text order.
    pub fn bindings(&self, var: Variable<'_>) -> impl Iterator<Item = Binding<'a>> + '_ {
        let bindings = &self.data.bindings;
        let start = bindings.partition_point(|b| b.var < var.id);
        bindings[start..].iter().take_while(move |b| b.var == var.id).map(|b| Binding {
            kind: b.kind,
            name: self.tree.token(b.name),
            node: self.tree.node(b.node),
            initialized_at: b.initialized_at,
        })
    }

    /// Every identifier that refers to a variable, declarations included, in text order.
    pub fn references(&self, var: Variable<'_>) -> impl Iterator<Item = Reference<'a>> + '_ {
        let data = &self.data;
        let var_of = move |index: &u32| match data.refs[*index as usize].target {
            Ref::Var(v) => v,
            Ref::Global(_) => u32::MAX,
        };
        let start = data.by_var.partition_point(|i| var_of(i) < var.id);
        data.by_var[start..].iter().take_while(move |i| var_of(i) == var.id).map(move |&i| {
            let record = data.refs[i as usize];
            Reference { token: self.tree.token(record.token), access: record.access }
        })
    }

    /// Whether an identifier refers to a `let`, `const`, `using` or class at a point where
    /// it is not yet initialized, so that using it throws: it comes before the end of the
    /// declaration in the text and runs as part of the same function, not later in a
    /// nested one.
    #[must_use]
    pub fn before_initialization(&self, ident: SyntaxToken<'_>) -> bool {
        let Target::Variable(var) = self.resolve_token(ident) else { return false };
        let at = ident.text_range().start;
        let Some(binding) = self.bindings(var).find(|b| b.initialized_at.is_some()) else { return false };
        if binding.initialized_at.is_none_or(|end| at >= end) || binding.name == ident {
            return false;
        }
        let mut scope = Some(self.scope_of(self.tree.token(ident.id()).parent()));
        while let Some(current) = scope.filter(|s| s.id != var.scope.id) {
            if current.kind == ScopeKind::Function {
                return false;
            }
            scope = self.parent(current);
        }
        true
    }

    /// The scope in which an expression or statement is evaluated.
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

/// A name declared in a scope, before variables are known.
struct Bound<'a> {
    scope: u32,
    name: SyntaxToken<'a>,
    kind: BindingKind,
    node: NodeId,
    initialized_at: Option<u32>,
    /// The name of a function or class expression, which a parameter or variable of the
    /// same name hides.
    own_name: bool,
}

/// An identifier to resolve.
struct Use<'a> {
    token: SyntaxToken<'a>,
    scope: u32,
    spaces: u8,
    access: Access,
}

/// Walks the tree in preorder, opening scopes and noting what each declares and where each
/// name is evaluated; then resolves the names. Preorder is the order of the node array,
/// so the walk needs no stack of its own beyond the regions it is in.
struct Collector<'a> {
    tree: &'a SyntaxTree,
    scopes: Vec<ScopeRecord>,
    regions: Vec<Region>,
    /// The regions yet to be entered, as their first node and scope, the next one last.
    /// Regions are noted for the children of the node being visited, and every node noted
    /// earlier and not yet reached comes after that node's subtree, so pushing the
    /// children last first keeps the stack in order.
    starts: Vec<(u32, u32)>,
    bound: Vec<Bound<'a>>,
    uses: Vec<Use<'a>>,
    /// The node ranges of the bodies of `with` statements.
    with_bodies: Vec<(u32, u32)>,
}

impl<'a> Collector<'a> {
    fn new(tree: &'a SyntaxTree) -> Self {
        Self {
            tree,
            scopes: Vec::new(),
            regions: Vec::new(),
            starts: Vec::new(),
            bound: Vec::new(),
            uses: Vec::new(),
            with_bodies: Vec::new(),
        }
    }

    fn run(mut self) -> Resolution {
        let root = self.tree.root();
        let file = self.open(ScopeKind::File, root, None);
        self.regions.push(Region { start: 0, end: self.end(root), scope: file, parent: None });
        let mut open = vec![0];
        for node in root.descendants().skip(1) {
            let id = node.id().0;
            while open.len() > 1 && self.regions[open[open.len() - 1] as usize].end <= id {
                open.pop();
            }
            let parent = open[open.len() - 1];
            if let Some(&(_, scope)) = self.starts.last().filter(|(start, _)| *start == id) {
                self.starts.pop();
                open.push(index_u32(self.regions.len()));
                self.regions.push(Region { start: id, end: self.end(node), scope, parent: Some(parent) });
            }
            let scope = self.regions[open[open.len() - 1] as usize].scope;
            if let Some(inner) = self.visit(node, scope) {
                let parent = open[open.len() - 1];
                open.push(index_u32(self.regions.len()));
                self.regions.push(Region {
                    start: id,
                    end: self.end(node),
                    scope: inner,
                    parent: Some(parent),
                });
            }
        }
        self.resolve()
    }

    fn end(&self, node: SyntaxNode<'_>) -> u32 {
        self.tree.nodes()[node.id().index()].subtree_end
    }

    fn open(&mut self, kind: ScopeKind, node: SyntaxNode<'a>, parent: Option<u32>) -> u32 {
        self.scopes.push(ScopeRecord { kind, node: node.id(), parent });
        index_u32(self.scopes.len() - 1)
    }

    /// Makes the subtrees of the children of `node` for which `pick` holds regions of
    /// `scope`.
    fn regions_of(&mut self, node: SyntaxNode<'a>, scope: u32, pick: impl Fn(SyntaxNode<'a>) -> bool) {
        let first = self.starts.len();
        self.starts.extend(node.children().filter(|c| pick(*c)).map(|c| (c.id().0, scope)));
        self.starts[first..].reverse();
    }

    /// Notes what a node declares and uses, and returns the scope it opens if that scope
    /// covers the node's whole subtree.
    fn visit(&mut self, node: SyntaxNode<'a>, scope: u32) -> Option<u32> {
        let kind = node.kind();
        match kind {
            k if k == NAME_REF => self.name_ref(node, scope),
            k if k == SHORTHAND_PROPERTY => {
                if let Some(name) = node.first_token() {
                    self.uses.push(Use { token: name, scope, spaces: VALUE, access: access(node) });
                }
            }
            k if k == EXPORT_SPECIFIER => self.export_specifier(node, scope),
            k if k == TYPE_REF => {
                if let Some(first) = node.first_token() {
                    self.uses.push(Use { token: first, scope, spaces: TYPE, access: Access::Read });
                }
            }
            k if k == TYPE_QUERY => {
                if let Some(first) = node.child_tokens().nth(1) {
                    self.uses.push(Use { token: first, scope, spaces: VALUE, access: Access::Read });
                }
            }
            k if k == ENTITY_NAME => {
                if let Some(first) = node.first_token() {
                    self.uses.push(Use { token: first, scope, spaces: VALUE | TYPE, access: Access::Read });
                }
            }
            k if [JSX_OPENING_ELEMENT, JSX_CLOSING_ELEMENT, JSX_SELF_CLOSING_ELEMENT, JSX_MEMBER_NAME]
                .contains(&k) =>
            {
                self.jsx_name(node, scope);
            }
            _ => return self.declaration(node, scope),
        }
        None
    }

    /// Notes what a node declares, and returns the scope it opens if that scope covers the
    /// node's whole subtree.
    fn declaration(&mut self, node: SyntaxNode<'a>, scope: u32) -> Option<u32> {
        let kind = node.kind();
        match kind {
            k if k == VAR_DECL => self.var_decl(node, scope),
            k if k == CATCH_CLAUSE => {
                let inner = self.open(ScopeKind::Block, node, Some(scope));
                if let Some(declarator) = node.child(DECLARATOR) {
                    self.pattern(declarator.first_child(), inner, BindingKind::Catch, declarator, None);
                }
                return Some(inner);
            }
            k if [FUNCTION_DECL, FUNCTION_EXPR, ARROW_FUNCTION].contains(&k) => {
                return Some(self.function(node, scope));
            }
            k if [METHOD, CONSTRUCTOR, GET_ACCESSOR, SET_ACCESSOR].contains(&k) => {
                let inner = self.open(ScopeKind::Function, node, Some(scope));
                self.regions_of(node, inner, |c| {
                    [TYPE_PARAMS, PARAM_LIST, TYPE_ANNOTATION, BLOCK].contains(&c.kind())
                });
            }
            k if k == STATIC_BLOCK => {
                let inner = self.open(ScopeKind::Function, node, Some(scope));
                self.regions_of(node, inner, |c| c.kind() == BLOCK);
            }
            k if k == PARAM => self.param(node, scope),
            k if k == BLOCK => {
                let owner = node.parent().map(SyntaxNode::kind);
                let own_scope = owner.is_none_or(|o| {
                    ![FUNCTION_DECL, FUNCTION_EXPR, ARROW_FUNCTION, METHOD, CONSTRUCTOR, GET_ACCESSOR]
                        .contains(&o)
                        && ![SET_ACCESSOR, STATIC_BLOCK, CATCH_CLAUSE].contains(&o)
                });
                if own_scope {
                    return Some(self.open(ScopeKind::Block, node, Some(scope)));
                }
            }
            k if [FOR_STMT, FOR_IN_STMT, FOR_OF_STMT].contains(&k) => {
                return Some(self.open(ScopeKind::Block, node, Some(scope)));
            }
            k if k == SWITCH_STMT => {
                let inner = self.open(ScopeKind::Block, node, Some(scope));
                self.regions_of(node, inner, |c| c.kind() == CASE_CLAUSE || c.kind() == DEFAULT_CLAUSE);
            }
            k if k == WITH_STMT => {
                if let Some(body) = node.children().nth(1) {
                    self.with_bodies.push((body.id().0, self.end(body)));
                }
            }
            k if k == CLASS_DECL || k == CLASS_EXPR => self.class(node, scope),
            _ => return self.type_declaration(node, scope),
        }
        None
    }

    /// Notes what a TypeScript declaration declares, and returns the scope it opens if that
    /// scope covers the node's whole subtree.
    fn type_declaration(&mut self, node: SyntaxNode<'a>, scope: u32) -> Option<u32> {
        let kind = node.kind();
        match kind {
            k if k == INTERFACE_DECL || k == TYPE_ALIAS_DECL => {
                let binding =
                    if k == INTERFACE_DECL { BindingKind::Interface } else { BindingKind::TypeAlias };
                self.declare_name(node, scope, binding, None);
                if node.child(TYPE_PARAMS).is_some() {
                    let inner = self.open(ScopeKind::Type, node, Some(scope));
                    self.regions_of(node, inner, |c| c.kind() != NAME);
                }
            }
            k if [
                FUNCTION_TYPE,
                CONSTRUCTOR_TYPE,
                CALL_SIGNATURE,
                CONSTRUCT_SIGNATURE,
                MAPPED_TYPE,
                CONDITIONAL_TYPE,
            ]
            .contains(&k) =>
            {
                return Some(self.open(ScopeKind::Type, node, Some(scope)));
            }
            k if k == METHOD_SIGNATURE => {
                let inner = self.open(ScopeKind::Type, node, Some(scope));
                self.regions_of(node, inner, |c| {
                    [TYPE_PARAMS, PARAM_LIST, TYPE_ANNOTATION].contains(&c.kind())
                });
            }
            k if k == TYPE_PARAM => self.declare_name(node, scope, BindingKind::TypeParameter, None),
            k if k == ENUM_DECL => {
                self.declare_name(node, scope, BindingKind::Enum, None);
                let inner = self.open(ScopeKind::Enum, node, Some(scope));
                self.regions_of(node, inner, |c| c.kind() == ENUM_MEMBER);
                for member in node.children().filter(|c| c.kind() == ENUM_MEMBER) {
                    if let Some(name) = member.child_token(IDENT) {
                        self.declare(inner, name, BindingKind::EnumMember, member, None);
                    }
                }
            }
            k if k == MODULE_DECL => {
                self.declare_name(node, scope, BindingKind::Namespace, None);
                let inner = self.open(ScopeKind::Namespace, node, Some(scope));
                self.regions_of(node, inner, |c| c.kind() == MODULE_BLOCK);
            }
            k if k == IMPORT_DECL => self.import(node, scope),
            k if k == IMPORT_EQUALS_DECL => {
                let binding = if node.child_token(TYPE_KW).is_some() {
                    BindingKind::TypeImport
                } else {
                    BindingKind::Import
                };
                self.declare_name(node, scope, binding, None);
            }
            _ => {}
        }
        None
    }

    fn name_ref(&mut self, node: SyntaxNode<'a>, scope: u32) {
        let Some(token) = node.first_token() else { return };
        let parent = node.parent().map(SyntaxNode::kind);
        if parent == Some(BREAK_STMT) || parent == Some(CONTINUE_STMT) {
            return;
        }
        let spaces = if names_type(node) { TYPE } else { VALUE };
        self.uses.push(Use { token, scope, spaces, access: access(node) });
    }

    /// `export { a as b }` without `from` exports the local `a`.
    fn export_specifier(&mut self, node: SyntaxNode<'a>, scope: u32) {
        if node
            .parent()
            .and_then(SyntaxNode::parent)
            .is_none_or(|e| e.kind() != EXPORT_DECL || e.child_token(FROM_KW).is_some())
        {
            return;
        }
        let tokens: Vec<SyntaxToken<'a>> = node.child_tokens().collect();
        let local = match tokens.as_slice() {
            [modifier, name, ..] if modifier.kind() == TYPE_KW && name.kind() != AS_KW => *name,
            [name, ..] => *name,
            [] => return,
        };
        self.uses.push(Use { token: local, scope, spaces: VALUE | TYPE, access: Access::Read });
    }

    /// The tag of a JSX element names a variable if it is capitalized, as `<Button>`, or
    /// the start of a member name, as `<ui.Button>`; lowercase tags are elements of the
    /// platform.
    fn jsx_name(&mut self, node: SyntaxNode<'a>, scope: u32) {
        let Some(first) = node.child_tokens().find(|t| t.kind() != LT && t.kind() != SLASH) else {
            return;
        };
        if node.kind() != JSX_MEMBER_NAME {
            let is_tag = node.first_child().is_none_or(|c| c.text_range().start > first.text_range().start);
            if !is_tag
                || !first.text().first().is_some_and(|c| c.is_ascii_uppercase() || *c == b'_' || *c == b'$')
            {
                return;
            }
        }
        if first.kind() == IDENT {
            self.uses.push(Use { token: first, scope, spaces: VALUE, access: Access::Read });
        }
    }

    fn var_decl(&mut self, node: SyntaxNode<'a>, mut scope: u32) {
        let tokens = node.child_tokens();
        let kind = tokens
            .map(SyntaxToken::kind)
            .find_map(|k| match k {
                k if k == VAR_KW => Some(BindingKind::Var),
                k if k == LET_KW => Some(BindingKind::Let),
                k if k == CONST_KW => Some(BindingKind::Const),
                k if k == USING_KW || k == AWAIT_KW => Some(BindingKind::Using),
                _ => None,
            })
            .unwrap_or(BindingKind::Let);
        if kind == BindingKind::Var {
            while !self.scopes[scope as usize].kind.holds_var() {
                scope = self.scopes[scope as usize].parent.unwrap_or(0);
            }
        }
        let in_for_head =
            node.parent().is_some_and(|p| [FOR_STMT, FOR_IN_STMT, FOR_OF_STMT].contains(&p.kind()));
        for declarator in node.children().filter(|c| c.kind() == DECLARATOR) {
            let initialized_at = (kind != BindingKind::Var).then(|| {
                let end = if in_for_head { node } else { declarator };
                end.text_range().end
            });
            self.pattern(declarator.first_child(), scope, kind, declarator, initialized_at);
        }
    }

    /// A function: its name belongs to the scope around a declaration and to the function
    /// itself for an expression; everything else, parameters included, to the function.
    fn function(&mut self, node: SyntaxNode<'a>, scope: u32) -> u32 {
        let inner = self.open(ScopeKind::Function, node, Some(scope));
        if let Some(name) = node.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) {
            if node.kind() == FUNCTION_DECL {
                self.declare(scope, name, BindingKind::Function, node, None);
            } else if node.kind() == FUNCTION_EXPR {
                self.bound.push(Bound {
                    scope: inner,
                    name,
                    kind: BindingKind::Function,
                    node: node.id(),
                    initialized_at: None,
                    own_name: true,
                });
                self.uses.push(Use { token: name, scope: inner, spaces: VALUE, access: Access::Declaration });
            } else {
                // The parameter of `x => x`.
                self.declare(inner, name, BindingKind::Parameter, node, None);
            }
        }
        inner
    }

    fn param(&mut self, node: SyntaxNode<'a>, scope: u32) {
        let function = node.parent().filter(|p| p.kind() == PARAM_LIST).and_then(SyntaxNode::parent);
        let real = function.is_some_and(|f| {
            [FUNCTION_DECL, FUNCTION_EXPR, ARROW_FUNCTION, METHOD, CONSTRUCTOR, GET_ACCESSOR, SET_ACCESSOR]
                .contains(&f.kind())
        });
        if !real {
            return;
        }
        let binding = node.children().find(|c| [NAME, OBJECT_PATTERN, ARRAY_PATTERN].contains(&c.kind()));
        if binding.is_some_and(|b| b.first_token().is_some_and(|t| t.kind() == THIS_KW)) {
            return;
        }
        self.pattern(binding, scope, BindingKind::Parameter, node, None);
    }

    fn class(&mut self, node: SyntaxNode<'a>, scope: u32) {
        let body_start = node.child(CLASS_BODY).map(|b| b.text_range().start);
        let inner = self.open(ScopeKind::Class, node, Some(scope));
        if node.kind() == CLASS_DECL {
            self.declare_name(node, scope, BindingKind::Class, body_start);
        } else if let Some(name) = node.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) {
            self.bound.push(Bound {
                scope: inner,
                name,
                kind: BindingKind::Class,
                node: node.id(),
                initialized_at: body_start,
                own_name: true,
            });
            self.uses.push(Use {
                token: name,
                scope: inner,
                spaces: VALUE | TYPE,
                access: Access::Declaration,
            });
        }
        self.regions_of(node, inner, |c| {
            [TYPE_PARAMS, EXTENDS_CLAUSE, IMPLEMENTS_CLAUSE, CLASS_BODY].contains(&c.kind())
        });
    }

    fn import(&mut self, node: SyntaxNode<'a>, scope: u32) {
        let type_only = crate::syntax::type_only_import(node);
        let Some(clause) = node.child(IMPORT_CLAUSE) else { return };
        let kind = |type_only: bool| if type_only { BindingKind::TypeImport } else { BindingKind::Import };
        if let Some(name) = clause.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) {
            self.declare(scope, name, kind(type_only), clause, None);
        }
        for part in clause.children() {
            if part.kind() == NAMESPACE_IMPORT {
                self.declare_name(part, scope, kind(type_only), None);
            }
            for specifier in part.children().filter(|s| s.kind() == IMPORT_SPECIFIER) {
                let marked = specifier.child_token(TYPE_KW).is_some();
                if let Some(name) = specifier
                    .children()
                    .filter(|c| c.kind() == NAME)
                    .last()
                    .and_then(tx0_syntax::SyntaxNode::first_token)
                {
                    self.declare(scope, name, kind(type_only || marked), specifier, None);
                }
            }
        }
    }

    /// Declares the identifier of the first `NAME` child of `node`.
    fn declare_name(
        &mut self,
        node: SyntaxNode<'a>,
        scope: u32,
        kind: BindingKind,
        initialized_at: Option<u32>,
    ) {
        if let Some(name) = node.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) {
            self.declare(scope, name, kind, node, initialized_at);
        }
    }

    /// Declares the names a binding pattern binds: a name, or the names in an object or
    /// array pattern, at any depth.
    fn pattern(
        &mut self,
        binding: Option<SyntaxNode<'a>>,
        scope: u32,
        kind: BindingKind,
        node: SyntaxNode<'a>,
        initialized_at: Option<u32>,
    ) {
        let mut stack: Vec<SyntaxNode<'a>> = binding.into_iter().collect();
        while let Some(binding) = stack.pop() {
            match binding.kind() {
                k if k == NAME => {
                    if let Some(name) = binding.first_token() {
                        self.declare(scope, name, kind, node, initialized_at);
                    }
                }
                k if k == OBJECT_PATTERN || k == ARRAY_PATTERN => {
                    stack.extend(binding.children().filter(|c| c.kind() == BINDING_ELEMENT));
                }
                k if k == BINDING_ELEMENT => {
                    // The binding comes before the default value, after any property name.
                    for element in binding.elements() {
                        match element {
                            Element::Token(t) if t.kind() == EQ => break,
                            Element::Node(n) if [NAME, OBJECT_PATTERN, ARRAY_PATTERN].contains(&n.kind()) => {
                                stack.push(n);
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn declare(
        &mut self,
        scope: u32,
        name: SyntaxToken<'a>,
        kind: BindingKind,
        node: SyntaxNode<'a>,
        initialized_at: Option<u32>,
    ) {
        self.bound.push(Bound { scope, name, kind, node: node.id(), initialized_at, own_name: false });
        self.uses.push(Use { token: name, scope, spaces: kind.spaces(), access: Access::Declaration });
    }

    fn resolve(self) -> Resolution {
        // Names are numbered once; variables are then found through a list per name, which
        // usually has one entry, instead of a map keyed by scope and text.
        let mut names = Names::new();
        let mut table = ScopeTable::default();
        let mut records = Vec::new();
        let mut bindings = Vec::new();
        // Own names of function and class expressions last, so that they only declare a
        // variable when nothing else in their scope has the name.
        let ordered =
            self.bound.iter().filter(|b| !b.own_name).chain(self.bound.iter().filter(|b| b.own_name));
        for bound in ordered {
            let name = names.intern(bound.name.text());
            let found = table.find(bound.scope, name);
            if bound.own_name && found.is_some() {
                continue;
            }
            let var = found.unwrap_or_else(|| {
                records.push(VarRecord { scope: bound.scope, name: bound.name.id(), spaces: 0 });
                let var = index_u32(records.len() - 1);
                table.add(bound.scope, name, var);
                var
            });
            records[var as usize].spaces |= bound.kind.spaces();
            bindings.push(BindingRecord {
                var,
                kind: bound.kind,
                name: bound.name.id(),
                node: bound.node,
                initialized_at: bound.initialized_at,
            });
        }
        bindings.sort_by_key(|b| (b.var, b.name));
        // The first binding of each variable names it; bindings are sorted by variable.
        for (i, binding) in bindings.iter().enumerate() {
            if i == 0 || bindings[i - 1].var != binding.var {
                records[binding.var as usize].name = binding.name;
            }
        }
        let mut refs: Vec<RefRecord> = Vec::with_capacity(self.uses.len());
        refs.extend(
            self.uses
                .iter()
                .filter(|u| u.access == Access::Declaration || !self.in_with(u.token))
                .filter_map(|u| {
                    let text = u.token.text();
                    let target = self.lookup(&table, &records, names.get(text), text, u.scope, u.spaces)?;
                    Some(RefRecord { token: u.token.id(), target, access: u.access })
                }),
        );
        refs.sort_by_key(|r| r.token);
        refs.dedup_by_key(|r| r.token);
        let by_var = refs_by_var(&refs, records.len());
        // Each variable has its own scope and name, so the keys are distinct and an unstable
        // sort gives the same order; the texts are looked up once, not per comparison.
        let mut keyed: Vec<(u32, &[u8], u32)> = (0..index_u32(records.len()))
            .map(|v| (records[v as usize].scope, self.tree.token(records[v as usize].name).text(), v))
            .collect();
        keyed.sort_unstable();
        let by_name: Vec<u32> = keyed.into_iter().map(|(_, _, v)| v).collect();
        Resolution {
            scopes: self.scopes,
            regions: self.regions,
            vars: records,
            bindings,
            refs,
            by_var,
            by_name,
            with_bodies: self.with_bodies,
        }
    }

    fn in_with(&self, token: SyntaxToken<'_>) -> bool {
        if self.with_bodies.is_empty() {
            return false;
        }
        let node = token.parent().id().0;
        self.with_bodies.iter().any(|&(start, end)| (start..end).contains(&node))
    }

    /// What the name `text`, numbered `name` if anything declares it, refers to when looked
    /// up among `wanted` spaces in `scope`.
    fn lookup(
        &self,
        table: &ScopeTable,
        records: &[VarRecord],
        name: Option<NameId>,
        text: &[u8],
        scope: u32,
        wanted: u8,
    ) -> Option<Ref> {
        if let Some(name) = name {
            let mut current = Some(scope);
            while let Some(id) = current {
                if let Some(var) = table.find(id, name)
                    && records[var as usize].spaces & wanted != 0
                {
                    return Some(Ref::Var(var));
                }
                current = self.scopes[id as usize].parent;
            }
        }
        if wanted & VALUE == 0 {
            return None;
        }
        let global = GLOBALS.binary_search_by(|g| g.as_bytes().cmp(text)).ok()?;
        Some(Ref::Global(GLOBALS[global]))
    }
}

/// The positions in `refs` of the references to variables, ordered by variable and, within
/// a variable, by token. `refs` is ordered by token, so placing each reference in the bucket
/// of its variable, in order, gives that order in one pass.
fn refs_by_var(refs: &[RefRecord], vars: usize) -> Vec<u32> {
    let mut starts = vec![0u32; vars + 1];
    for r in refs {
        if let Ref::Var(var) = r.target {
            starts[var as usize + 1] += 1;
        }
    }
    for v in 1..starts.len() {
        starts[v] += starts[v - 1];
    }
    let mut by_var = vec![0u32; starts[vars] as usize];
    for (i, r) in (0u32..).zip(refs) {
        if let Ref::Var(var) = r.target {
            let slot = &mut starts[var as usize];
            by_var[*slot as usize] = i;
            *slot += 1;
        }
    }
    by_var
}

/// Whether a `NAME_REF` names a type: the base type of an `implements` clause or of an
/// interface's `extends` clause, or the namespace that qualifies one.
fn names_type(name: SyntaxNode<'_>) -> bool {
    let Some(heritage) = name.ancestors().find(|a| a.kind() != MEMBER_EXPR) else {
        return false;
    };
    if heritage.kind() != HERITAGE_TYPE {
        return false;
    }
    match heritage.parent() {
        Some(clause) if clause.kind() == IMPLEMENTS_CLAUSE => true,
        Some(clause) if clause.kind() == EXTENDS_CLAUSE => {
            clause.parent().is_some_and(|owner| owner.kind() == INTERFACE_DECL)
        }
        _ => false,
    }
}

/// The references that change a variable which only bindings of one of `kinds` declare,
/// with the binding that declares it. Files with a `with` statement or with syntax errors
/// give none, since what their names refer to is not certain.
pub(crate) fn writes_to<'a>(scopes: &Scopes<'a>, kinds: &[BindingKind]) -> Vec<(Binding<'a>, Reference<'a>)> {
    if !scopes.data.with_bodies.is_empty() || !scopes.tree.errors().is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for var in scopes.variables() {
        let mut bindings = scopes.bindings(var);
        let (Some(binding), None) = (bindings.next(), bindings.next()) else { continue };
        if !kinds.contains(&binding.kind) {
            continue;
        }
        out.extend(scopes.references(var).filter(|r| r.access.writes()).map(|r| (binding, r)));
    }
    out
}

/// How the expression `node` is used as a target: a `NAME_REF`, shorthand property or
/// array or object literal is written when it is assigned to, directly or inside a
/// destructuring target.
pub(crate) fn access(node: SyntaxNode<'_>) -> Access {
    let mut child = node;
    while let Some(parent) = child.parent().filter(|p| is_wrapper(*p, child)) {
        child = parent;
    }
    let Some(parent) = child.parent() else { return Access::Read };
    let kind = parent.kind();
    if kind == ASSIGN_EXPR && parent.first_child() == Some(child) {
        let plain = crate::syntax::operation(parent).is_some_and(|op| op.operator == "=");
        return if plain { Access::Write } else { Access::ReadWrite };
    }
    if (kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
        && parent.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
    {
        return Access::ReadWrite;
    }
    if is_for_target(parent, child) {
        return Access::Write;
    }
    // An element of an array or object literal that is the target of a destructuring
    // assignment.
    let mut parent = parent;
    while is_pattern_part(parent, child) {
        child = parent;
        let Some(next) = child.parent() else { return Access::Read };
        parent = next;
        let kind = parent.kind();
        let plain_assign = kind == ASSIGN_EXPR
            && parent.first_child() == Some(child)
            && crate::syntax::operation(parent).is_some_and(|op| op.operator == "=");
        if (plain_assign && [ARRAY_EXPR, OBJECT_EXPR].contains(&child.kind())) || is_for_target(parent, child)
        {
            return Access::Write;
        }
    }
    Access::Read
}

/// Whether `parent` only wraps `child`, without changing what it refers to as a target:
/// parentheses, `!`, `as`, `satisfies` and type assertions.
fn is_wrapper(parent: SyntaxNode<'_>, child: SyntaxNode<'_>) -> bool {
    let kind = parent.kind();
    kind == PAREN_EXPR
        || kind == NON_NULL_EXPR
        || ((kind == AS_EXPR || kind == SATISFIES_EXPR) && parent.first_child() == Some(child))
        || (kind == TYPE_ASSERTION && parent.children().last() == Some(child))
}

/// Whether `child` is the target in the head of a `for-in` or `for-of` statement `parent`.
fn is_for_target(parent: SyntaxNode<'_>, child: SyntaxNode<'_>) -> bool {
    (parent.kind() == FOR_IN_STMT || parent.kind() == FOR_OF_STMT)
        && parent.first_child() == Some(child)
        && child.kind() != VAR_DECL
}

/// Whether `child` is where a target would be inside the literal `parent`, if `parent` is
/// itself a destructuring target.
fn is_pattern_part(parent: SyntaxNode<'_>, child: SyntaxNode<'_>) -> bool {
    let kind = parent.kind();
    kind == ARRAY_EXPR
        || kind == OBJECT_EXPR
        || kind == SPREAD_ELEMENT
        || kind == PAREN_EXPR
        || kind == SHORTHAND_PROPERTY
        || (kind == PROPERTY && parent.children().last() == Some(child))
        || (kind == ASSIGN_EXPR && parent.first_child() == Some(child))
}

pub(crate) fn index_u32(index: usize) -> u32 {
    u32::try_from(index).expect("a syntax tree has fewer than 2^32 nodes")
}
