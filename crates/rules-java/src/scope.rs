//! Name resolution within one Java file.
//!
//! [`Scopes::new`] walks a file once and records which declaration each simple name in an
//! expression, a `NAME_REF`, refers to, under the scoping rules of the Java language:
//!
//! - A local variable is visible from its declarator to the end of its block. In a `switch`
//!   block with groups, that is the end of the whole switch block; in the head of a `for`
//!   statement, the end of the statement; in an enhanced `for`, its body.
//! - Parameters of methods, constructors and lambdas are visible in their declaration, the
//!   parameter of a `catch` clause in the clause, and a resource of a `try` statement in the
//!   later resources and the block, but not in its `catch` and `finally` clauses. A compact
//!   constructor of a record has the record's components as parameters.
//! - Fields, enum constants and record components are visible in the whole body of their
//!   class, and hide those of the same name in classes around it. A local variable or
//!   parameter hides a field.
//! - A pattern variable is visible where its pattern has matched: in the rest of a `&&`
//!   chain, in the branch of an `if` or a conditional expression that runs when the
//!   `instanceof` is true, behind a negation in the branch that runs when it is false, in
//!   the body of a loop, and in the statements after an `if` or loop that can only be
//!   passed when the pattern matched, as after `if (!(o instanceof String s)) return;`. In
//!   a `switch`, a pattern's variables are visible in its guard and its case. Where it
//!   cannot be worked out here whether a statement can complete, as for a `switch` or `try`
//!   statement, the name after it is left unresolved rather than guessed.
//!
//! Only one file is seen, and some names cannot be resolved within it:
//!
//! - A class that extends or implements anything, which every anonymous class does, may
//!   inherit fields from a type declared elsewhere, and an inherited field hides the
//!   variables of the code around the class. A name inside such a class that is not
//!   declared in the class itself resolves to [`Target::Unknown`].
//! - A name that no declaration in the file reaches is a field inherited from elsewhere, a
//!   statically imported field, a type or a package, and resolves to [`Target::Unknown`].
//!   The case labels of a `switch` on an enum name its constants, whatever is in scope, and
//!   are left unresolved too.
//!
//! Types are a namespace of their own. [`Scopes::type_is`] answers whether a simple type
//! name means a given class, from the types the file declares and imports and its package.
//! The one gap is a class of the same package, declared in another file, which hides a
//! class of `java.lang` or one imported on demand: a file is taken to mean
//! `java.lang.String` by `String` unless it declares or imports another `String` itself.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};
use std::rc::Rc;
use tx0_syntax::FastMap;

use tx0_java::kind::{
    AMP2, ANNOTATION_TYPE_DECL, ARRAY_TYPE, BINARY_EXPR, BLOCK, CATCH_CLAUSE, CLASS_BODY, CLASS_DECL,
    CLASS_TYPE, COMPACT_CONSTRUCTOR_DECL, CONDITIONAL_EXPR, CONSTRUCTOR_DECL, DECLARATOR, DIMS, DO_STMT,
    DOT3, ENUM_BODY, ENUM_CONSTANT, ENUM_DECL, EXTENDS_CLAUSE, FIELD_ACCESS, FIELD_DECL, FOR_INIT, FOR_STMT,
    FOR_UPDATE, FOREACH_STMT, GUARD, IF_STMT, IMPLEMENTS_CLAUSE, IMPORT_DECL, INSTANCEOF_EXPR,
    INTERFACE_DECL, LABELED_STMT, LAMBDA_EXPR, LOCAL_VAR_DECL, METHOD_DECL, MODULE_KW, NAME, NAME_REF,
    NAME_TOKENS, NEW_EXPR, PACKAGE_DECL, PARAM, PARAM_LIST, PAREN_EXPR, PIPE2, PRIMITIVE_TYPE,
    QUALIFIED_NAME, RECORD_COMPONENT, RECORD_DECL, RECORD_HEADER, RECORD_PATTERN, RESOURCE, RESOURCE_SPEC,
    SOURCE_FILE, STAR, STATIC_KW, SWITCH_GROUP, SWITCH_LABEL, THIS_EXPR, TYPE_PARAM, TYPE_PATTERN,
    UNION_TYPE, VAR_TYPE, WHILE_STMT,
};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxToken, SyntaxTree, TokenId};

use crate::syntax::{breaks_out, completes, negates, operation};

/// What a name refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target<'a> {
    /// A variable, parameter, field, enum constant or record component declared in this
    /// file.
    Variable(Variable<'a>),
    /// Something declared elsewhere, a type or a package, or a name this file cannot settle.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VarKind {
    Local,
    Parameter,
    LambdaParameter,
    /// The parameter of a `catch` clause.
    CatchParameter,
    /// A resource of a `try` statement.
    Resource,
    /// A variable of a type pattern, in `instanceof` or a `case`.
    Pattern,
    Field,
    EnumConstant,
    RecordComponent,
}

impl VarKind {
    /// Whether the variable is a member of a class rather than local to code.
    #[must_use]
    pub fn is_member(self) -> bool {
        matches!(self, Self::Field | Self::EnumConstant | Self::RecordComponent)
    }
}

/// A declared variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Variable<'a> {
    pub kind: VarKind,
    /// The declared identifier.
    pub name: SyntaxToken<'a>,
    /// What declares it: the `DECLARATOR`, `PARAM`, `RESOURCE`, `TYPE_PATTERN`,
    /// `ENUM_CONSTANT` or `RECORD_COMPONENT`.
    pub node: SyntaxNode<'a>,
    /// The declared type, a `PRIMITIVE_TYPE`, `CLASS_TYPE`, `ARRAY_TYPE`, `VAR_TYPE` or
    /// `UNION_TYPE`; `None` for a lambda parameter without one and for an enum constant.
    pub ty: Option<SyntaxNode<'a>>,
    /// Whether brackets after the name, as in `int a[]`, or `...` make it an array of `ty`.
    pub array: bool,
    /// For a member, the declaration of its class: a type declaration, the `NEW_EXPR` of an
    /// anonymous class, an `ENUM_CONSTANT` with a body, or the `SOURCE_FILE` of a compact
    /// source file.
    pub owner: Option<SyntaxNode<'a>>,
    id: u32,
}

impl Variable<'_> {
    /// Whether the declaration has the given modifier keyword, such as `FINAL_KW`.
    #[must_use]
    pub fn has_modifier(&self, keyword: tx0_syntax::SyntaxKind) -> bool {
        let holder = if self.node.kind() == DECLARATOR { self.node.parent() } else { Some(self.node) };
        holder
            .and_then(|h| h.child(tx0_java::kind::MODIFIERS))
            .is_some_and(|m| m.child_tokens().any(|t| t.kind() == keyword))
    }
}

/// An import declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    /// The imported name without `.*`, as `java.util.List` or `java.util`.
    pub path: String,
    pub is_static: bool,
    /// Whether it ends in `.*`.
    pub on_demand: bool,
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
    vars: Vec<VarRecord>,
    /// Resolved identifiers and their variables, sorted by token.
    refs: Vec<(TokenId, u32)>,
    /// Positions in `refs`, sorted by variable and then by token: the references of each
    /// variable are one run, found by binary search rather than by a scan of all
    /// references of the file per question.
    by_var: Vec<u32>,
    /// The members (fields, enum constants, record components), sorted by owner, name and
    /// variable, so that a member is found by binary search.
    members: Vec<u32>,
    package: Option<String>,
    imports: Vec<Import>,
    /// The names of every type and type parameter the file declares, sorted.
    type_names: Vec<Vec<u8>>,
    /// The names of the top-level types, sorted.
    top_types: Vec<Vec<u8>>,
}

#[derive(Clone, Copy, Debug)]
struct VarRecord {
    kind: VarKind,
    name: TokenId,
    node: NodeId,
    ty: Option<NodeId>,
    array: bool,
    owner: Option<NodeId>,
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

    /// What a `NAME_REF` node refers to.
    #[must_use]
    pub fn resolve(&self, name: SyntaxNode<'_>) -> Target<'a> {
        match name.first_token() {
            Some(ident) if name.kind() == NAME_REF => self.resolve_token(ident),
            _ => Target::Unknown,
        }
    }

    /// What the identifier of a `NAME_REF` refers to.
    #[must_use]
    pub fn resolve_token(&self, ident: SyntaxToken<'_>) -> Target<'a> {
        let refs = &self.data.refs;
        match refs.binary_search_by_key(&ident.id(), |r| r.0) {
            Ok(i) => Target::Variable(self.variable(refs[i].1)),
            Err(_) => Target::Unknown,
        }
    }

    /// The variable an expression names: a `NAME_REF` that resolves, or `this.name` for a
    /// field declared in the class of `this`, possibly in parentheses.
    #[must_use]
    pub fn variable_of(&self, expr: SyntaxNode<'_>) -> Option<Variable<'a>> {
        let expr = crate::syntax::unparen(expr);
        if expr.kind() == NAME_REF {
            return match self.resolve(expr) {
                Target::Variable(var) => Some(var),
                Target::Unknown => None,
            };
        }
        self.this_field(expr)
    }

    /// The field that `this.name` refers to, if the class of `this` declares it. A field
    /// that is not declared there is inherited from a class this file may not show.
    #[must_use]
    pub fn this_field(&self, expr: SyntaxNode<'_>) -> Option<Variable<'a>> {
        if expr.kind() != FIELD_ACCESS {
            return None;
        }
        let this = expr.first_child().filter(|c| c.kind() == THIS_EXPR && c.first_child().is_none())?;
        let name = expr.last_token().filter(|t| NAME_TOKENS.contains(t.kind()))?;
        let owner = this_class(this)?;
        self.member(owner, name.text())
    }

    /// The field, enum constant or record component of the given name that a class declares.
    #[must_use]
    pub fn member(&self, owner: SyntaxNode<'_>, name: &[u8]) -> Option<Variable<'a>> {
        let (tree, vars) = (self.tree, &self.data.vars);
        let key = |v: u32| (vars[v as usize].owner, tree.token(vars[v as usize].name).text());
        let wanted = (Some(owner.id()), name);
        let first = self.data.members.partition_point(|&v| key(v) < wanted);
        let v = *self.data.members.get(first)?;
        (key(v) == wanted).then(|| self.variable(v))
    }

    /// Every variable of the file, in the order of their declarations.
    pub fn variables(&self) -> impl Iterator<Item = Variable<'a>> + '_ {
        (0..index_u32(self.data.vars.len())).map(|id| self.variable(id))
    }

    /// The identifiers that refer to a variable, in text order. The declaration is not
    /// among them.
    pub fn references(&self, var: Variable<'_>) -> impl Iterator<Item = SyntaxToken<'a>> + '_ {
        let (tree, refs, id) = (self.tree, &self.data.refs, var.id);
        let start = self.data.by_var.partition_point(|&i| refs[i as usize].1 < id);
        self.data.by_var[start..]
            .iter()
            .map(move |&i| refs[i as usize])
            .take_while(move |r| r.1 == id)
            .map(move |r| tree.token(r.0))
    }

    /// The package the file declares, if any.
    #[must_use]
    pub fn package(&self) -> Option<&str> {
        self.data.package.as_deref()
    }

    /// The import declarations of the file, in order.
    #[must_use]
    pub fn imports(&self) -> &[Import] {
        &self.data.imports
    }

    /// Whether the file declares a type or type parameter of this name anywhere.
    #[must_use]
    pub fn declares_type(&self, name: &[u8]) -> bool {
        self.data.type_names.binary_search_by(|n| n.as_slice().cmp(name)).is_ok()
    }

    /// Whether the simple type name `name`, used in this file, means the class `qualified`,
    /// such as `java.lang.String`: it is not a type or type parameter the file declares,
    /// unless the file is that class's own, and it is imported by name, imported on demand,
    /// in `java.lang` or in the file's package. See the [module documentation](self) for
    /// the one case this cannot see.
    #[must_use]
    pub fn type_is(&self, name: &[u8], qualified: &str) -> bool {
        let Some((package, simple)) = qualified.rsplit_once('.') else { return false };
        if simple.as_bytes() != name {
            return false;
        }
        if self.declares_type(name) {
            let own = self.package() == Some(package)
                && self.data.top_types.binary_search_by(|n| n.as_slice().cmp(name)).is_ok();
            return own;
        }
        let mut named = self.imports().iter().filter(|i| !i.on_demand && !i.is_static);
        // The last element of the path, which `simple` (without dots) must equal.
        let last_is =
            |path: &str| path.strip_suffix(simple).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'));
        if let Some(import) = named.find(|i| last_is(&i.path)) {
            return import.path == qualified;
        }
        package == "java.lang"
            || self.package() == Some(package)
            || self.imports().iter().any(|i| i.on_demand && !i.is_static && i.path == package)
    }

    fn variable(&self, id: u32) -> Variable<'a> {
        let record = self.data.vars[id as usize];
        let tree = self.tree;
        Variable {
            kind: record.kind,
            name: tree.token(record.name),
            node: tree.node(record.node),
            ty: record.ty.map(|t| tree.node(t)),
            array: record.array,
            owner: record.owner.map(|o| tree.node(o)),
            id,
        }
    }
}

/// The class that `this` refers to at a node: the declaration of the innermost class body
/// around it, as a `CLASS_DECL` or the `NEW_EXPR` of an anonymous class.
#[must_use]
pub fn this_class(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| a.kind() == CLASS_BODY || a.kind() == ENUM_BODY).and_then(SyntaxNode::parent)
}

/// A range of node ids, from the first to the one after the last.
type Range = (u32, u32);

/// A declaration and where it is visible, as ranges of node ids.
struct Decl {
    var: u32,
    start: u32,
    end: u32,
}

/// A name in an expression to resolve.
struct Use<'a> {
    token: SyntaxToken<'a>,
    node: u32,
    /// The body of the innermost class around the name that may inherit fields.
    uncertain: Option<(u32, u32)>,
}

/// Walks the tree in preorder, noting declarations with the ranges where they are visible
/// and the names to resolve; then resolves each name to the innermost visible declaration.
struct Collector<'a> {
    tree: &'a SyntaxTree,
    vars: Vec<VarRecord>,
    decls: Vec<Decl>,
    uses: Vec<Use<'a>>,
    /// Ranges where a name cannot be resolved, by a token with that name.
    ambiguous: Vec<(SyntaxToken<'a>, u32, u32)>,
    package: Option<String>,
    imports: Vec<Import>,
    type_names: Vec<Vec<u8>>,
    top_types: Vec<Vec<u8>>,
}

impl<'a> Collector<'a> {
    fn new(tree: &'a SyntaxTree) -> Self {
        Self {
            tree,
            vars: Vec::new(),
            decls: Vec::new(),
            uses: Vec::new(),
            ambiguous: Vec::new(),
            package: None,
            imports: Vec::new(),
            type_names: Vec::new(),
            top_types: Vec::new(),
        }
    }

    fn end(&self, node: SyntaxNode<'_>) -> u32 {
        self.tree.nodes()[node.id().index()].subtree_end
    }

    fn range(&self, node: SyntaxNode<'_>) -> (u32, u32) {
        (node.id().0, self.end(node))
    }

    fn run(mut self) -> Resolution {
        let root = self.tree.root();
        // The fields of a compact source file belong to its implicit class.
        let file = self.range(root);
        for field in root.children().filter(|c| c.kind() == FIELD_DECL) {
            self.fields(field, root, file);
        }
        // The bodies of open classes that may inherit fields, innermost last.
        let mut uncertain: Vec<(u32, u32)> = Vec::new();
        for node in root.descendants() {
            let id = node.id().0;
            while uncertain.last().is_some_and(|&(_, end)| end <= id) {
                uncertain.pop();
            }
            let kind = node.kind();
            match kind {
                k if k == NAME_REF => {
                    let in_label = node.parent().is_some_and(|p| p.kind() == SWITCH_LABEL);
                    if let Some(token) = node.first_token().filter(|_| !in_label) {
                        self.uses.push(Use { token, node: id, uncertain: uncertain.last().copied() });
                    }
                }
                k if k == CLASS_BODY || k == ENUM_BODY => {
                    let Some(owner) = node.parent() else { continue };
                    let range = self.range(node);
                    if inherits(owner) {
                        uncertain.push(range);
                    }
                    self.class_body(node, owner, range);
                }
                k if k == LOCAL_VAR_DECL => self.local(node),
                k if k == PARAM => self.param(node),
                k if k == COMPACT_CONSTRUCTOR_DECL => self.compact_constructor(node),
                k if k == RESOURCE => self.resource(node),
                k if k == TYPE_PATTERN => self.pattern(node),
                k if [
                    CLASS_DECL,
                    INTERFACE_DECL,
                    ENUM_DECL,
                    RECORD_DECL,
                    ANNOTATION_TYPE_DECL,
                    TYPE_PARAM,
                ]
                .contains(&k) =>
                {
                    if let Some(name) = node.child(NAME) {
                        self.type_names.push(name.text().to_vec());
                        if node.parent().is_some_and(|p| p.kind() == SOURCE_FILE) {
                            self.top_types.push(name.text().to_vec());
                        }
                    }
                }
                k if k == PACKAGE_DECL => {
                    self.package = node.child(QUALIFIED_NAME).map(|q| qualified(q));
                }
                k if k == IMPORT_DECL => self.import(node),
                _ => {}
            }
        }
        self.resolve()
    }

    fn import(&mut self, node: SyntaxNode<'a>) {
        if node.child_token(MODULE_KW).is_some() {
            return;
        }
        let Some(name) = node.child(QUALIFIED_NAME) else { return };
        self.imports.push(Import {
            path: qualified(name),
            is_static: node.child_token(STATIC_KW).is_some(),
            on_demand: node.child_token(STAR).is_some(),
        });
    }

    fn add(
        &mut self,
        kind: VarKind,
        name: SyntaxNode<'a>,
        node: SyntaxNode<'a>,
        ty: Option<SyntaxNode<'a>>,
        array: bool,
        owner: Option<SyntaxNode<'a>>,
    ) -> Option<u32> {
        let token = name.first_token().filter(|t| NAME_TOKENS.contains(t.kind()))?;
        self.vars.push(VarRecord {
            kind,
            name: token.id(),
            node: node.id(),
            ty: ty.map(SyntaxNode::id),
            array,
            owner: owner.map(SyntaxNode::id),
        });
        Some(index_u32(self.vars.len() - 1))
    }

    fn declare(
        &mut self,
        kind: VarKind,
        name: Option<SyntaxNode<'a>>,
        node: SyntaxNode<'a>,
        ty: Option<SyntaxNode<'a>>,
        array: bool,
        ranges: &[(u32, u32)],
    ) {
        let Some(name) = name else { return };
        if let Some(var) = self.add(kind, name, node, ty, array, None) {
            for &(start, end) in ranges {
                self.decls.push(Decl { var, start, end });
            }
        }
    }

    fn class_body(&mut self, body: SyntaxNode<'a>, owner: SyntaxNode<'a>, range: (u32, u32)) {
        for member in body.children() {
            match member.kind() {
                k if k == FIELD_DECL => self.fields(member, owner, range),
                k if k == ENUM_CONSTANT => {
                    if let Some(var) = member.child(NAME).and_then(|name| {
                        self.add(VarKind::EnumConstant, name, member, None, false, Some(owner))
                    }) {
                        self.decls.push(Decl { var, start: range.0, end: range.1 });
                    }
                }
                _ => {}
            }
        }
        if owner.kind() == RECORD_DECL {
            for component in owner.child(RECORD_HEADER).into_iter().flat_map(SyntaxNode::children) {
                if component.kind() != RECORD_COMPONENT {
                    continue;
                }
                let ty = type_child(component);
                let array = component.child_token(DOT3).is_some();
                if let Some(var) = component.child(NAME).and_then(|name| {
                    self.add(VarKind::RecordComponent, name, component, ty, array, Some(owner))
                }) {
                    self.decls.push(Decl { var, start: range.0, end: range.1 });
                }
            }
        }
    }

    fn fields(&mut self, field: SyntaxNode<'a>, owner: SyntaxNode<'a>, range: (u32, u32)) {
        let ty = type_child(field);
        for declarator in field.children().filter(|c| c.kind() == DECLARATOR) {
            let array = declarator.child(DIMS).is_some();
            if let Some(var) = declarator
                .child(NAME)
                .and_then(|name| self.add(VarKind::Field, name, declarator, ty, array, Some(owner)))
            {
                self.decls.push(Decl { var, start: range.0, end: range.1 });
            }
        }
    }

    fn local(&mut self, decl: SyntaxNode<'a>) {
        let Some(parent) = decl.parent() else { return };
        let ty = type_child(decl);
        let end = match parent.kind() {
            k if k == SWITCH_GROUP => parent.parent().map_or(self.end(parent), |b| self.end(b)),
            k if k == FOR_INIT => parent.parent().map_or(self.end(parent), |f| self.end(f)),
            _ => self.end(parent),
        };
        let body = (parent.kind() == FOREACH_STMT).then(|| parent.children().last()).flatten();
        for declarator in decl.children().filter(|c| c.kind() == DECLARATOR) {
            let start = body.map_or(declarator.id().0, |b| b.id().0);
            let array = declarator.child(DIMS).is_some();
            self.declare(VarKind::Local, declarator.child(NAME), declarator, ty, array, &[(start, end)]);
        }
    }

    fn param(&mut self, param: SyntaxNode<'a>) {
        let Some(parent) = param.parent() else { return };
        let (kind, scope) = match parent.kind() {
            k if k == PARAM_LIST => match parent.parent() {
                Some(owner) if owner.kind() == METHOD_DECL || owner.kind() == CONSTRUCTOR_DECL => {
                    (VarKind::Parameter, owner)
                }
                Some(owner) if owner.kind() == LAMBDA_EXPR => (VarKind::LambdaParameter, owner),
                _ => return,
            },
            k if k == LAMBDA_EXPR => (VarKind::LambdaParameter, parent),
            k if k == CATCH_CLAUSE => (VarKind::CatchParameter, parent),
            _ => return,
        };
        let ty = type_child(param);
        let array = param.child_token(DOT3).is_some() || param.child(DIMS).is_some();
        let range = self.range(scope);
        self.declare(kind, param.child(NAME), param, ty, array, &[range]);
    }

    /// The components of a record are the parameters of its compact constructor.
    fn compact_constructor(&mut self, ctor: SyntaxNode<'a>) {
        let record = ctor.parent().and_then(SyntaxNode::parent).filter(|r| r.kind() == RECORD_DECL);
        let range = self.range(ctor);
        for component in
            record.and_then(|r| r.child(RECORD_HEADER)).into_iter().flat_map(SyntaxNode::children)
        {
            if component.kind() == RECORD_COMPONENT {
                let ty = type_child(component);
                let array = component.child_token(DOT3).is_some();
                self.declare(VarKind::Parameter, component.child(NAME), component, ty, array, &[range]);
            }
        }
    }

    fn resource(&mut self, resource: SyntaxNode<'a>) {
        let Some(name) = resource.child(NAME) else { return };
        let block = resource
            .parent()
            .filter(|s| s.kind() == RESOURCE_SPEC)
            .and_then(SyntaxNode::parent)
            .and_then(|t| t.child(BLOCK));
        let Some(block) = block else { return };
        let ty = type_child(resource);
        let range = (resource.id().0, self.end(block));
        self.declare(VarKind::Resource, Some(name), resource, ty, false, &[range]);
    }

    fn pattern(&mut self, pattern: SyntaxNode<'a>) {
        let Some(name) = pattern.child(NAME) else { return };
        let mut top = pattern;
        while let Some(parent) = top.parent().filter(|p| p.kind() == RECORD_PATTERN) {
            top = parent;
        }
        let Some(context) = top.parent() else { return };
        let ty = type_child(pattern);
        let array = false;
        if context.kind() == SWITCH_LABEL {
            if let Some(case) = context.parent() {
                let range = self.range(case);
                self.declare(VarKind::Pattern, Some(name), pattern, ty, array, &[range]);
            }
        } else if context.kind() == INSTANCEOF_EXPR {
            let (ranges, ambiguous) = self.flow(context);
            if let Some(token) = name.first_token() {
                for (start, end) in ambiguous {
                    self.ambiguous.push((token, start, end));
                }
            }
            self.declare(VarKind::Pattern, Some(name), pattern, ty, array, &ranges);
        }
    }

    /// Where the variables of a pattern in an `instanceof` are visible, and where it cannot
    /// be told whether they are.
    fn flow(&self, test: SyntaxNode<'a>) -> (Vec<Range>, Vec<Range>) {
        let mut ranges = Vec::new();
        let mut ambiguous = Vec::new();
        let mut when_true = true;
        let mut child = test;
        while let Some(parent) = child.parent() {
            let kind = parent.kind();
            let first = parent.first_child() == Some(child);
            if kind == PAREN_EXPR {
            } else if negates(parent) {
                when_true = !when_true;
            } else if kind == BINARY_EXPR {
                let Some(op) = operation(parent) else { break };
                let and = parent.child_token(AMP2).is_some() && op.operator == "&&";
                let or = parent.child_token(PIPE2).is_some() && op.operator == "||";
                if !((and && when_true) || (or && !when_true)) {
                    break;
                }
                if first {
                    ranges.push(self.range(op.right));
                }
            } else if kind == CONDITIONAL_EXPR {
                if first && let Some(branch) = parent.children().nth(if when_true { 1 } else { 2 }) {
                    ranges.push(self.range(branch));
                }
                break;
            } else if kind == IF_STMT {
                if !first {
                    break;
                }
                let then = parent.children().nth(1);
                let otherwise = parent.children().nth(2);
                let branch = if when_true { then } else { otherwise };
                if let Some(branch) = branch {
                    ranges.push(self.range(branch));
                }
                // Introduced after the `if` when the branch that runs on a failed match cannot
                // complete and the other can.
                let introduced = match (when_true, then, otherwise) {
                    (false, Some(then), None) => completes(then).map(|c| !c),
                    (_, Some(then), Some(otherwise)) => {
                        let (taken, other) = if when_true { (then, otherwise) } else { (otherwise, then) };
                        match (completes(other), completes(taken)) {
                            (Some(false), Some(true)) => Some(true),
                            (Some(true), _) | (_, Some(false)) => Some(false),
                            _ => None,
                        }
                    }
                    _ => Some(false),
                };
                self.after(parent, introduced, &mut ranges, &mut ambiguous);
                break;
            } else if kind == WHILE_STMT || kind == FOR_STMT || kind == DO_STMT {
                let is_condition = match kind {
                    k if k == DO_STMT => parent.children().nth(1) == Some(child),
                    k if k == WHILE_STMT => first,
                    _ => {
                        parent.children().any(|c| c == child)
                            && child.kind() != FOR_INIT
                            && child.kind() != FOR_UPDATE
                            && parent.children().last() != Some(child)
                    }
                };
                if !is_condition {
                    break;
                }
                if when_true && kind != DO_STMT {
                    if let Some(body) = parent.children().last() {
                        ranges.push(self.range(body));
                    }
                    if let Some(update) = parent.child(FOR_UPDATE) {
                        ranges.push(self.range(update));
                    }
                }
                if !when_true {
                    let introduced = Some(!breaks_out(parent));
                    self.after(parent, introduced, &mut ranges, &mut ambiguous);
                }
                break;
            } else if kind == GUARD {
                if when_true {
                    let case = parent.parent().and_then(SyntaxNode::parent);
                    if let Some(case) = case {
                        let label_end = self.end(parent);
                        ranges.push((label_end, self.end(case)));
                    }
                }
                break;
            } else {
                break;
            }
            child = parent;
        }
        (ranges, ambiguous)
    }

    /// Adds the statements after `stmt` in its block to `ranges` if `introduced`, or to
    /// `ambiguous` if that is not known.
    fn after(
        &self,
        stmt: SyntaxNode<'a>,
        introduced: Option<bool>,
        ranges: &mut Vec<(u32, u32)>,
        ambiguous: &mut Vec<(u32, u32)>,
    ) {
        if introduced == Some(false) {
            return;
        }
        let mut stmt = stmt;
        while let Some(labeled) = stmt.parent().filter(|p| p.kind() == LABELED_STMT) {
            stmt = labeled;
        }
        let Some(parent) = stmt.parent().filter(|p| p.kind() == BLOCK || p.kind() == SWITCH_GROUP) else {
            return;
        };
        let range = (self.end(stmt), self.end(parent));
        if range.0 >= range.1 {
            return;
        }
        match introduced {
            Some(true) => ranges.push(range),
            _ => ambiguous.push(range),
        }
    }

    fn resolve(mut self) -> Resolution {
        let tree = self.tree;
        let mut by_name: FastMap<&'a [u8], Vec<usize>> = FastMap::default();
        for (i, decl) in self.decls.iter().enumerate() {
            let name = tree.token(self.vars[decl.var as usize].name).text();
            by_name.entry(name).or_default().push(i);
        }
        // The uses of each declared name, in preorder as collected.
        let mut uses_by_name: FastMap<&'a [u8], Vec<usize>> = FastMap::default();
        for (u, use_) in self.uses.iter().enumerate() {
            let name = use_.token.text();
            if by_name.contains_key(name) {
                uses_by_name.entry(name).or_default().push(u);
            }
        }
        let mut ambiguous_by_name: FastMap<&[u8], Vec<Range>> = FastMap::default();
        for (token, start, end) in &self.ambiguous {
            ambiguous_by_name.entry(token.text()).or_default().push((*start, *end));
        }
        // Each name is resolved in one sweep over its uses, which come in increasing node
        // order: declarations enter when their range starts and leave when the smallest of
        // them has ended. The smallest visible range wins, then the latest start, then the
        // first declaration.
        let mut refs = Vec::new();
        for (name, uses) in &uses_by_name {
            let mut candidates = by_name[name].clone();
            candidates.sort_by_key(|&i| self.decls[i].start);
            let mut next = 0;
            let mut visible: BTreeSet<(u32, Reverse<u32>, usize)> = BTreeSet::new();
            let mut hidden = ambiguous_by_name.get(name).cloned().unwrap_or_default();
            hidden.sort_unstable();
            let mut next_hidden = 0;
            let mut hidden_ends: BinaryHeap<Reverse<u32>> = BinaryHeap::new();
            for &u in uses {
                let use_ = &self.uses[u];
                let n = use_.node;
                while let Some(&i) = candidates.get(next).filter(|&&i| self.decls[i].start <= n) {
                    let d = &self.decls[i];
                    visible.insert((d.end.saturating_sub(d.start), Reverse(d.start), i));
                    next += 1;
                }
                while visible.first().is_some_and(|&(.., i)| self.decls[i].end <= n) {
                    visible.pop_first();
                }
                let Some(&(.., best)) = visible.first() else { continue };
                let best = &self.decls[best];
                while let Some(&(_, end)) = hidden.get(next_hidden).filter(|&&(start, _)| start <= n) {
                    hidden_ends.push(Reverse(end));
                    next_hidden += 1;
                }
                while hidden_ends.peek().is_some_and(|&Reverse(end)| end <= n) {
                    hidden_ends.pop();
                }
                if !hidden_ends.is_empty() {
                    continue;
                }
                if use_.uncertain.is_some_and(|(start, end)| end - start < best.end - best.start) {
                    continue;
                }
                refs.push((use_.token.id(), best.var));
            }
        }
        refs.sort_by_key(|r| r.0);
        refs.dedup_by_key(|r| r.0);
        // A stable sort by variable keeps the token order within each variable.
        let mut by_var: Vec<u32> = (0..index_u32(refs.len())).collect();
        by_var.sort_by_key(|&i| refs[i as usize].1);
        let vars = &self.vars;
        let mut members: Vec<u32> =
            (0..index_u32(vars.len())).filter(|&v| vars[v as usize].kind.is_member()).collect();
        members.sort_by_key(|&v| (vars[v as usize].owner, tree.token(vars[v as usize].name).text(), v));
        self.type_names.sort();
        self.type_names.dedup();
        self.top_types.sort();
        self.top_types.dedup();
        Resolution {
            vars: self.vars,
            refs,
            by_var,
            members,
            package: self.package,
            imports: self.imports,
            type_names: self.type_names,
            top_types: self.top_types,
        }
    }
}

/// Whether a class may inherit fields from a type this file does not show: it extends or
/// implements something, or is anonymous. An enum constant's body extends its enum, whose
/// fields are visible around it anyway.
fn inherits(owner: SyntaxNode<'_>) -> bool {
    owner.kind() == NEW_EXPR
        || owner.child(EXTENDS_CLAUSE).is_some()
        || owner.child(IMPLEMENTS_CLAUSE).is_some()
}

/// The declared type among the children of a declaration.
pub(crate) fn type_child(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.children()
        .find(|c| [PRIMITIVE_TYPE, CLASS_TYPE, ARRAY_TYPE, VAR_TYPE, UNION_TYPE].contains(&c.kind()))
}

/// A qualified name as text, without whitespace or comments.
fn qualified(name: SyntaxNode<'_>) -> String {
    let parts: Vec<String> = name
        .tokens()
        .filter(|t| NAME_TOKENS.contains(t.kind()))
        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
        .collect();
    parts.join(".")
}

fn index_u32(index: usize) -> u32 {
    u32::try_from(index).expect("a syntax tree has fewer than 2^32 nodes")
}
