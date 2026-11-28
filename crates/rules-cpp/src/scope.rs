//! Name resolution within one C++ file, as written, without preprocessing.
//!
//! [`Scopes::new`] walks a file once and records which declaration each name in an
//! expression (a `NAME_REF`) and each type name refers to, under the scoping rules C++
//! shares with C, with the additions of C++ that matter for local variables:
//!
//! - The members of a class, struct or union are fields of it, looked up through it as the
//!   fields of a C struct are, and not visible as plain names elsewhere. A name inside a
//!   member function that no local declaration reaches stays unknown, since it may be a
//!   member.
//! - The parameters of a lambda are visible in its body; a `catch` parameter in its handler;
//!   a template parameter in its template. A declaration in the condition of `if`, `while`
//!   or `switch`, or in the head of a range `for`, is visible to the end of the statement.
//! - A segment of a qualified name, as `size` in `std::size`, does not resolve, since it
//!   names a member of a namespace or class.
//!
//! - A name declared in a block is visible from its declarator to the end of the block, so
//!   that `int x = x;` reads the new `x`. A name declared in the head of a `for` statement
//!   is visible to the end of the statement.
//! - The parameters of a function definition are visible in its body, those of a
//!   declaration only in the rest of their list, as in `void f(int n, int a[n]);`. The
//!   declarations of a K&R definition give its parameters their types.
//! - A name declared outside any function is visible from its declarator to the end of the
//!   file. Variables, functions, type names and enumerators share one namespace; an
//!   enumerator is visible after its own definition, in the scope of its `enum`.
//! - The tags of structs, unions and enums are a namespace of their own, with the same
//!   scopes; the fields of a struct or union are looked up through it, see
//!   [`Scopes::field`]. Labels are visible in the whole function they are in.
//!
//! What the preprocessor does is not seen, and the resolution gives up where it matters:
//!
//! - A name that is defined as a macro anywhere in the file, also in a branch the parser did
//!   not read, resolves to [`Target::Macro`] wherever it occurs, whatever is declared.
//! - A name that no declaration in the file reaches is declared in a header, made by a
//!   macro, or a macro itself, and resolves to [`Target::Unknown`].
//! - A statement or declaration in a block that the parser read as a macro use, such as
//!   `list_for_each_entry(pos, head, node) { ... }` or `static DEFINE_MUTEX(lock);`, and a
//!   call of a name in capitals that stands alone as a statement, such as
//!   `DECLARE_BITMAP(mask, 64);`, may declare the names it is given. From there to the end of
//!   the block, those names resolve to [`Target::Unknown`] instead of to declarations further
//!   out.
//! - A declaration in a branch of a conditional directive with other branches is marked
//!   [`Decl::conditional`]: the other branches may declare the same name with another type,
//!   and only one of them may have been read. Groups whose choice is settled whatever the
//!   macros, `#if 0`, `#if 1` and tests for `__cplusplus`, do not count, nor do include
//!   guards, which have one branch. A name declared twice in one scope, which happens when
//!   the branches were all read, is marked [`Decl::redeclared`]. Rules that depend on a
//!   declaration's type leave both alone.

use std::collections::HashMap;
use std::rc::Rc;

use tx0_cpp::kind::{
    ARG_LIST, CATCH_CLAUSE, CLASS_SPEC, COMPOUND_STMT, DECLARATION, DEFINE_DIRECTIVE, ENUM_SPEC, ENUMERATOR,
    ENUMERATOR_LIST, EXPR_STMT, EXTERN_KW, FOR_RANGE_STMT, FOR_STMT, FUNCTION_DEF, GOTO_STMT, IDENT, IF_STMT,
    INACTIVE, INIT_DECLARATOR, LABEL, LAMBDA_EXPR, MACRO_ARG, MACRO_INVOCATION, MACRO_SPECIFIER, MACRO_STMT,
    MEMBER_LIST, NAME, NAME_REF, PARAM, PARAM_LIST, QUALIFIED_NAME, SPECIFIERS, STATIC_KW, SWITCH_STMT,
    TEMPLATE_PARAM_LIST, THREAD_LOCAL_KW, TRANSLATION_UNIT, TYPEDEF_KW, TYPEDEF_NAME, WHILE_STMT,
};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxToken, SyntaxTree, TokenId};

use crate::syntax::{CONDITIONALS, DECLARATORS, declarator_name_node};
use crate::types;

/// What a declaration declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeclKind {
    /// A variable of a block without `static` or `extern`.
    Local,
    /// A variable of a block with `static`, `extern` or `thread_local`.
    StaticLocal,
    Parameter,
    /// A parameter of a template that is a value, as `N` in `template <int N>`: a constant.
    TemplateParameter,
    /// A variable declared outside any function.
    Global,
    Function,
    Typedef,
    Enumerator,
    /// A member of a struct or union.
    Field,
    Label,
    /// The tag of a struct, union or enum, where it is defined with a body.
    Tag,
}

/// A declaration of a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decl<'a> {
    pub kind: DeclKind,
    /// The declared identifier.
    pub name: SyntaxToken<'a>,
    /// What declares it: an `INIT_DECLARATOR`, `PARAM`, `FIELD_DECLARATOR`, `ENUMERATOR`,
    /// `FUNCTION_DEF` or `LABEL`, or the `STRUCT_SPEC`, `UNION_SPEC` or `ENUM_SPEC` of a tag.
    pub node: SyntaxNode<'a>,
    /// The declarator, which holds the pointers, arrays and parameters of the declared type:
    /// `*p[4]` in `char *p[4]`. `None` for enumerators, labels and tags.
    pub declarator: Option<SyntaxNode<'a>>,
    /// The specifiers, which hold the rest of the type: `static unsigned int`.
    pub specifiers: Option<SyntaxNode<'a>>,
    /// Declared in a branch of a conditional directive that has other branches.
    pub conditional: bool,
    /// The name is declared more than once in the same scope, other than a function.
    pub redeclared: bool,
    id: u32,
}

impl Decl<'_> {
    /// Whether it declares an object: a variable or a parameter.
    #[must_use]
    pub fn is_object(&self) -> bool {
        matches!(self.kind, DeclKind::Local | DeclKind::StaticLocal | DeclKind::Parameter | DeclKind::Global)
    }

    /// Whether this is the one declaration of its name in its scope in every configuration
    /// of the preprocessor, as far as the file shows.
    #[must_use]
    pub fn certain(&self) -> bool {
        !self.conditional && !self.redeclared
    }
}

/// What a name refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target<'a> {
    Decl(Decl<'a>),
    /// A name defined as a macro somewhere in the file.
    Macro,
    /// Something declared in another file, made by a macro, or that cannot be settled.
    Unknown,
}

/// What the names of one file refer to. See the [module documentation](self).
#[derive(Debug)]
pub struct Scopes<'a> {
    tree: &'a SyntaxTree,
    data: Rc<Resolution>,
}

/// The names of one file and what they refer to, by node and token ids, so that it can be
/// kept apart from the tree and shared between rules.
#[derive(Debug, Default)]
pub struct Resolution {
    decls: Vec<Record>,
    /// Resolved identifiers, sorted by token, with a declaration or one of the codes below.
    refs: Vec<(TokenId, u32)>,
    /// The fields of structs and unions, by the node of their owner, sorted.
    fields: Vec<(NodeId, u32)>,
    /// The tags of struct, union and enum specifiers without a body, and their definitions.
    tag_refs: Vec<(NodeId, u32)>,
    /// Names defined as macros, sorted.
    macros: Vec<Vec<u8>>,
    /// Names with a declaration in the ordinary namespace anywhere in the file, sorted.
    declared: Vec<Vec<u8>>,
    /// Names declared as functions anywhere in the file, sorted.
    functions: Vec<Vec<u8>>,
    regions: Regions,
}

const UNKNOWN: u32 = u32::MAX;
const MACRO: u32 = u32::MAX - 1;

#[derive(Clone, Copy, Debug)]
struct Record {
    kind: DeclKind,
    name: TokenId,
    node: NodeId,
    declarator: Option<NodeId>,
    specifiers: Option<NodeId>,
    conditional: bool,
    redeclared: bool,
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

    /// What a `NAME_REF` or `TYPEDEF_NAME` node refers to.
    #[must_use]
    pub fn resolve(&self, name: SyntaxNode<'_>) -> Target<'a> {
        match name.first_token() {
            Some(ident) if name.kind() == NAME_REF || name.kind() == TYPEDEF_NAME => {
                self.resolve_token(ident)
            }
            _ => Target::Unknown,
        }
    }

    /// What an identifier in an expression or a type name refers to.
    #[must_use]
    pub fn resolve_token(&self, ident: SyntaxToken<'_>) -> Target<'a> {
        let refs = &self.data.refs;
        match refs.binary_search_by_key(&ident.id(), |r| r.0) {
            Ok(i) => match refs[i].1 {
                UNKNOWN => Target::Unknown,
                MACRO => Target::Macro,
                id => Target::Decl(self.decl(id)),
            },
            Err(_) => Target::Unknown,
        }
    }

    /// The declaration an expression names, if it is a name, possibly in parentheses, that
    /// resolves to one.
    #[must_use]
    pub fn decl_of(&self, expr: SyntaxNode<'_>) -> Option<Decl<'a>> {
        let expr = crate::syntax::unparen(expr);
        if expr.kind() != NAME_REF {
            return None;
        }
        match self.resolve(expr) {
            Target::Decl(decl) => Some(decl),
            _ => None,
        }
    }

    /// Whether a name is defined as a macro anywhere in the file.
    #[must_use]
    pub fn is_macro(&self, name: &[u8]) -> bool {
        self.data.macros.binary_search_by(|m| m.as_slice().cmp(name)).is_ok()
    }

    /// Whether the file declares something of this name in the ordinary namespace anywhere,
    /// or defines it as a macro.
    #[must_use]
    pub fn mentions(&self, name: &[u8]) -> bool {
        self.is_macro(name) || self.data.declared.binary_search_by(|m| m.as_slice().cmp(name)).is_ok()
    }

    /// Whether the file declares a function of this name, and nothing else of the name.
    #[must_use]
    pub fn declares_function(&self, name: &[u8]) -> bool {
        !self.is_macro(name) && self.data.functions.binary_search_by(|m| m.as_slice().cmp(name)).is_ok()
    }

    /// The definition of the struct, union or enum a specifier names: the specifier itself
    /// if it has a body, else the definition its tag resolves to.
    #[must_use]
    pub fn tag_of(&self, spec: SyntaxNode<'_>) -> Option<Decl<'a>> {
        let tags = &self.data.tag_refs;
        let i = tags.binary_search_by_key(&spec.id(), |r| r.0).ok()?;
        Some(self.decl(tags[i].1))
    }

    /// The field of a struct or union definition, looked up also in the anonymous structs
    /// and unions among its fields.
    #[must_use]
    pub fn field(&self, owner: SyntaxNode<'_>, name: &[u8]) -> Option<Decl<'a>> {
        let fields = &self.data.fields;
        let start = fields.partition_point(|f| f.0 < owner.id());
        fields[start..]
            .iter()
            .take_while(|f| f.0 == owner.id())
            .map(|f| self.decl(f.1))
            .find(|d| d.name.text() == name)
    }

    /// The identifiers that refer to a declaration, in text order. The declaration is not
    /// among them.
    pub fn references(&self, decl: Decl<'_>) -> impl Iterator<Item = SyntaxToken<'a>> + '_ {
        let tree = self.tree;
        let id = decl.id;
        self.data.refs.iter().filter(move |r| r.1 == id).map(move |r| tree.token(r.0))
    }

    /// Where the branches of conditional directives are.
    #[must_use]
    pub fn regions(&self) -> &Regions {
        &self.data.regions
    }

    fn decl(&self, id: u32) -> Decl<'a> {
        let record = self.data.decls[id as usize];
        let tree = self.tree;
        Decl {
            kind: record.kind,
            name: tree.token(record.name),
            node: tree.node(record.node),
            declarator: record.declarator.map(|d| tree.node(d)),
            specifiers: record.specifiers.map(|s| tree.node(s)),
            conditional: record.conditional,
            redeclared: record.redeclared,
            id,
        }
    }
}

/// The branches of the conditional directives of a file, by byte offsets.
#[derive(Debug, Default)]
pub struct Regions {
    /// The branches of groups with more than one branch whose choice is not settled in the
    /// file, from the end of a directive to the start of the next one of the group.
    alternatives: Vec<(u32, u32)>,
    /// The offsets of conditional directives, sorted.
    conditionals: Vec<u32>,
}

impl Regions {
    /// Whether an offset is in a branch of a conditional directive with other branches.
    #[must_use]
    pub fn in_alternative(&self, offset: u32) -> bool {
        self.alternatives.iter().any(|&(start, end)| start <= offset && offset < end)
    }

    /// Whether a conditional directive stands between two offsets.
    #[must_use]
    pub fn conditional_between(&self, start: u32, end: u32) -> bool {
        let i = self.conditionals.partition_point(|&o| o < start);
        self.conditionals.get(i).is_some_and(|&o| o < end)
    }

    fn of(tree: &SyntaxTree) -> Self {
        let mut regions = Self::default();
        // Each open group: whether its choice is settled, and the starts of its branches.
        let mut open: Vec<(bool, Vec<u32>)> = Vec::new();
        let close = |regions: &mut Self, (settled, starts): (bool, Vec<u32>), end: u32| {
            if !settled && starts.len() > 1 {
                let ends = starts.iter().skip(1).copied().chain(std::iter::once(end));
                regions.alternatives.extend(starts.iter().copied().zip(ends));
            }
        };
        for directive in tree.root().descendants().filter(|n| CONDITIONALS.contains(&n.kind())) {
            let range = directive.text_range();
            regions.conditionals.push(range.start);
            let word = directive.tokens().nth(1).map_or(&b""[..], |t| t.text());
            match word {
                b"if" | b"ifdef" | b"ifndef" => {
                    let settled = settled_condition(directive);
                    open.push((settled, vec![range.end]));
                }
                b"endif" => {
                    if let Some(group) = open.pop() {
                        close(&mut regions, group, range.start);
                    }
                }
                _ => {
                    if let Some((_, starts)) = open.last_mut() {
                        starts.push(range.end);
                    }
                }
            }
        }
        let end = u32::try_from(tree.text().len()).unwrap_or(u32::MAX);
        while let Some(group) = open.pop() {
            close(&mut regions, group, end);
        }
        regions.conditionals.sort_unstable();
        regions.alternatives.sort_unstable();
        regions
    }
}

/// Whether the first condition of a group settles which branch is read whatever the
/// macros: `#if 0`, `#if 1`, and tests for C++, which is never compiled from a C file.
fn settled_condition(directive: SyntaxNode<'_>) -> bool {
    let operands: Vec<&[u8]> = directive.tokens().skip(2).map(tx0_syntax::SyntaxToken::text).collect();
    matches!(operands.as_slice(), [b"0" | b"1"]) || operands.contains(&&b"__cplusplus"[..])
}

/// A declaration with the range of node ids where it is visible, and the node of its scope.
/// Scopes nest, so of the scopes around a node the innermost has the highest id; two
/// declarations are in the same scope if they have the same scope node, even where nested
/// scopes end at the same node.
#[derive(Clone, Copy)]
struct Visible {
    decl: u32,
    start: u32,
    end: u32,
    scope: u32,
}

/// A name to resolve.
struct Use<'a> {
    token: SyntaxToken<'a>,
    node: u32,
}

/// Walks the tree in preorder, noting declarations with the ranges of node ids where they
/// are visible and the names to resolve; then resolves each name to the innermost visible
/// declaration.
struct Collector<'a> {
    tree: &'a SyntaxTree,
    decls: Vec<Record>,
    ordinary: HashMap<&'a [u8], Vec<Visible>>,
    tags: HashMap<&'a [u8], Vec<Visible>>,
    labels: HashMap<&'a [u8], Vec<Visible>>,
    uses: Vec<Use<'a>>,
    tag_uses: Vec<(SyntaxNode<'a>, SyntaxToken<'a>)>,
    label_uses: Vec<Use<'a>>,
    fields: Vec<(NodeId, u32)>,
    tag_refs: Vec<(NodeId, u32)>,
    macros: Vec<Vec<u8>>,
    /// The parameter lists of function definitions.
    definition_params: Vec<NodeId>,
    regions: Regions,
}

impl<'a> Collector<'a> {
    fn new(tree: &'a SyntaxTree) -> Self {
        Self {
            tree,
            decls: Vec::new(),
            ordinary: HashMap::new(),
            tags: HashMap::new(),
            labels: HashMap::new(),
            uses: Vec::new(),
            tag_uses: Vec::new(),
            label_uses: Vec::new(),
            fields: Vec::new(),
            tag_refs: Vec::new(),
            macros: Vec::new(),
            definition_params: Vec::new(),
            regions: Regions::of(tree),
        }
    }

    fn end(&self, node: SyntaxNode<'_>) -> u32 {
        self.tree.nodes()[node.id().index()].subtree_end
    }

    fn run(mut self) -> Resolution {
        let root = self.tree.root();
        for node in root.descendants() {
            let kind = node.kind();
            match kind {
                // A segment of a qualified name, as `bar` in `foo::bar`, names a member of
                // a namespace or class, not what the plain name refers to.
                k if k == NAME_REF && node.parent().is_none_or(|p| p.kind() != QUALIFIED_NAME) => {
                    if let Some(token) = node.first_token() {
                        self.uses.push(Use { token, node: node.id().0 });
                    }
                }
                k if k == TYPEDEF_NAME => {
                    if let Some(token) = node.first_token().filter(|t| t.kind() == IDENT) {
                        self.uses.push(Use { token, node: node.id().0 });
                    }
                }
                k if k == DEFINE_DIRECTIVE => {
                    if let Some(name) = node.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) {
                        self.macros.push(name.text().to_vec());
                    }
                }
                k if k == DECLARATION => self.declaration(node),
                k if k == FUNCTION_DEF => self.function(node),
                k if k == PARAM => self.param(node),
                k if k == ENUMERATOR => self.enumerator(node),
                k if k == CLASS_SPEC || k == ENUM_SPEC => self.tag(node),
                k if k == LABEL => self.label(node),
                k if k == GOTO_STMT => {
                    if let Some(token) = node.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) {
                        self.label_uses.push(Use { token, node: node.id().0 });
                    }
                }
                k if k == MACRO_STMT || k == MACRO_INVOCATION => self.macro_use(node),
                k if k == EXPR_STMT => {
                    let call = node.first_child().filter(|c| c.kind() == tx0_cpp::kind::CALL_EXPR);
                    let callee =
                        call.and_then(tx0_syntax::SyntaxNode::first_child).filter(|c| c.kind() == NAME_REF);
                    if callee.is_some_and(|c| looks_like_macro(c.text())) {
                        self.macro_use(node);
                    }
                }
                _ => {}
            }
        }
        self.inactive_macros();
        self.finish()
    }

    /// Macros defined in branches the parser did not read.
    fn inactive_macros(&mut self) {
        let tree = self.tree;
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        let pieces = (0..count).flat_map(|i| tree.token(TokenId(i)).leading_trivia());
        for piece in pieces.filter(|p| p.kind() == INACTIVE) {
            let text = piece.text();
            for line in text.split(|&b| b == b'\n') {
                let line = trim(line);
                let Some(rest) = line.strip_prefix(b"#") else { continue };
                let Some(rest) = trim(rest).strip_prefix(b"define") else { continue };
                let rest = trim(rest);
                let name: Vec<u8> =
                    rest.iter().copied().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').collect();
                if !name.is_empty() {
                    self.macros.push(name);
                }
            }
        }
    }

    fn add(&mut self, record: Record, namespace: Namespace, start: u32, scope: SyntaxNode<'_>) -> u32 {
        let (end, scope) = (self.end(scope), scope.id().0);
        let id = u32::try_from(self.decls.len()).expect("fewer declarations than nodes");
        self.decls.push(record);
        let name = self.tree.token(record.name).text();
        let map = match namespace {
            Namespace::Ordinary => &mut self.ordinary,
            Namespace::Tag => &mut self.tags,
            Namespace::Label => &mut self.labels,
        };
        map.entry(name).or_default().push(Visible { decl: id, start, end, scope });
        id
    }

    /// Hides a name from a node to the end of its scope, where a macro may declare it.
    fn hide(&mut self, name: &'a [u8], start: u32, scope: SyntaxNode<'_>) {
        let (end, scope) = (self.end(scope), scope.id().0);
        self.ordinary.entry(name).or_default().push(Visible { decl: UNKNOWN, start, end, scope });
    }

    /// The node of the scope a declaration at `node` belongs to.
    fn scope_of(&self, node: SyntaxNode<'a>) -> SyntaxNode<'a> {
        let mut child = node;
        for ancestor in node.ancestors() {
            let kind = ancestor.kind();
            if [
                COMPOUND_STMT,
                FOR_STMT,
                TRANSLATION_UNIT,
                PARAM_LIST,
                MEMBER_LIST,
                FOR_RANGE_STMT,
                IF_STMT,
                WHILE_STMT,
                SWITCH_STMT,
                CATCH_CLAUSE,
            ]
            .contains(&kind)
            {
                return ancestor;
            }
            // The declarations of a K&R definition's parameters.
            if kind == FUNCTION_DEF && child.kind() == DECLARATION {
                return ancestor;
            }
            child = ancestor;
        }
        self.tree.root()
    }

    fn at_file_scope(node: SyntaxNode<'_>) -> bool {
        node.ancestors()
            .find(|a| [COMPOUND_STMT, TRANSLATION_UNIT, PARAM_LIST, MEMBER_LIST].contains(&a.kind()))
            .is_some_and(|a| a.kind() == TRANSLATION_UNIT)
    }

    fn declaration(&mut self, decl: SyntaxNode<'a>) {
        if decl.parent().is_some_and(|p| p.kind() == MEMBER_LIST) {
            self.member(decl);
            return;
        }
        let specifiers = decl.child(SPECIFIERS);
        let has = |kind| specifiers.is_some_and(|s| s.child_tokens().any(|t| t.kind() == kind));
        let typedef = has(TYPEDEF_KW);
        let storage = has(STATIC_KW) || has(EXTERN_KW) || has(THREAD_LOCAL_KW);
        let scope = self.scope_of(decl);
        let file_scope = Self::at_file_scope(decl);
        let knr = decl.parent().is_some_and(|p| p.kind() == FUNCTION_DEF);
        let conditional = self.regions.in_alternative(decl.text_range().start);
        let typeless = specifiers.is_none_or(|s| !types::names_a_type(s));
        for init in decl.children().filter(|c| c.kind() == INIT_DECLARATOR) {
            let Some(declarator) = init.first_child().filter(|c| DECLARATORS.contains(&c.kind())) else {
                continue;
            };
            if typeless && !file_scope {
                // `DEFINE_LOCK(name);` in a block, read as a declaration without a type.
                self.macro_use(init);
                continue;
            }
            let Some(name) = declarator_name_node(declarator) else { continue };
            let Some(token) = name.first_token() else { continue };
            let kind = if typedef {
                DeclKind::Typedef
            } else if types::declares_function(declarator) {
                DeclKind::Function
            } else if knr {
                DeclKind::Parameter
            } else if file_scope {
                DeclKind::Global
            } else if storage {
                DeclKind::StaticLocal
            } else {
                DeclKind::Local
            };
            let record = Record {
                kind,
                name: token.id(),
                node: init.id(),
                declarator: Some(declarator.id()),
                specifiers: specifiers.map(tx0_syntax::SyntaxNode::id),
                conditional,
                redeclared: false,
            };
            if knr && self.replace_param(token.text(), scope.id().0, record) {
                continue;
            }
            self.add(record, Namespace::Ordinary, name.id().0, scope);
        }
    }

    /// Gives a parameter of a K&R definition, declared by name only, its declaration.
    fn replace_param(&mut self, name: &[u8], scope: u32, record: Record) -> bool {
        let Some(visible) = self.ordinary.get(name) else { return false };
        let Some(param) = visible.iter().rev().find(|v| v.scope == scope && v.decl != UNKNOWN) else {
            return false;
        };
        let target = &mut self.decls[param.decl as usize];
        if target.kind != DeclKind::Parameter || target.declarator.is_some() {
            return false;
        }
        *target = record;
        true
    }

    fn function(&mut self, def: SyntaxNode<'a>) {
        let Some(declarator) = def.children().find(|c| DECLARATORS.contains(&c.kind())) else { return };
        if let Some(params) = types::definition_params(declarator) {
            self.definition_params.push(params.id());
        }
        let Some(name) = declarator_name_node(declarator) else { return };
        let Some(token) = name.first_token() else { return };
        let record = Record {
            kind: DeclKind::Function,
            name: token.id(),
            node: def.id(),
            declarator: Some(declarator.id()),
            specifiers: def.child(SPECIFIERS).map(tx0_syntax::SyntaxNode::id),
            conditional: self.regions.in_alternative(def.text_range().start),
            redeclared: false,
        };
        let scope = self.scope_of(def);
        self.add(record, Namespace::Ordinary, name.id().0, scope);
    }

    fn param(&mut self, param: SyntaxNode<'a>) {
        let Some(list) = param.parent() else { return };
        let scope = match list.kind() {
            k if k == PARAM_LIST => {
                let owner = list.parent();
                if self.definition_params.contains(&list.id()) {
                    list.ancestors().find(|a| a.kind() == FUNCTION_DEF).unwrap_or(list)
                } else if let Some(lambda) = owner.filter(|o| o.kind() == LAMBDA_EXPR) {
                    lambda
                } else {
                    list
                }
            }
            k if k == CATCH_CLAUSE => list,
            k if k == TEMPLATE_PARAM_LIST => list.parent().unwrap_or(list),
            _ => return,
        };
        let specifiers = param.child(SPECIFIERS);
        let declarator = param.children().find(|c| DECLARATORS.contains(&c.kind()));
        let Some(name) = declarator.and_then(declarator_name_node) else { return };
        let Some(token) = name.first_token() else { return };
        let record = Record {
            kind: if list.kind() == TEMPLATE_PARAM_LIST {
                DeclKind::TemplateParameter
            } else {
                DeclKind::Parameter
            },
            name: token.id(),
            node: param.id(),
            // A bare name in the identifier list of a K&R definition has no declarator of
            // its own; the declarations before the body give it one.
            declarator: declarator.filter(|_| specifiers.is_some()).map(tx0_syntax::SyntaxNode::id),
            specifiers: specifiers.map(tx0_syntax::SyntaxNode::id),
            conditional: self.regions.in_alternative(param.text_range().start),
            redeclared: false,
        };
        self.add(record, Namespace::Ordinary, name.id().0, scope);
    }

    /// A declaration among the members of a class, struct or union.
    fn member(&mut self, field: SyntaxNode<'a>) {
        let Some(owner) =
            field.parent().filter(|p| p.kind() == MEMBER_LIST).and_then(tx0_syntax::SyntaxNode::parent)
        else {
            return;
        };
        let specifiers = field.child(SPECIFIERS);
        let conditional = self.regions.in_alternative(field.text_range().start);
        let declarators: Vec<_> = field.children().filter(|c| c.kind() == INIT_DECLARATOR).collect();
        if declarators.is_empty() {
            // An anonymous struct or union, whose fields are fields of the owner.
            let inner = specifiers.and_then(|s| s.children().find(|c| c.kind() == CLASS_SPEC));
            if let Some(inner) = inner.filter(|i| i.child(NAME).is_none()) {
                let record = Record {
                    kind: DeclKind::Field,
                    name: inner.first_token().map_or(TokenId(0), tx0_syntax::SyntaxToken::id),
                    node: inner.id(),
                    declarator: None,
                    specifiers: specifiers.map(tx0_syntax::SyntaxNode::id),
                    conditional,
                    redeclared: false,
                };
                let id = u32::try_from(self.decls.len()).expect("fewer declarations than nodes");
                self.decls.push(record);
                self.fields.push((owner.id(), id));
            }
            return;
        }
        for declarator_node in declarators {
            let Some(declarator) = declarator_node.children().find(|c| DECLARATORS.contains(&c.kind()))
            else {
                continue;
            };
            let Some(token) = declarator_name_node(declarator).and_then(tx0_syntax::SyntaxNode::first_token)
            else {
                continue;
            };
            let record = Record {
                kind: DeclKind::Field,
                name: token.id(),
                node: declarator_node.id(),
                declarator: Some(declarator.id()),
                specifiers: specifiers.map(tx0_syntax::SyntaxNode::id),
                conditional,
                redeclared: false,
            };
            let id = u32::try_from(self.decls.len()).expect("fewer declarations than nodes");
            self.decls.push(record);
            self.fields.push((owner.id(), id));
        }
    }

    fn enumerator(&mut self, enumerator: SyntaxNode<'a>) {
        let Some(token) = enumerator.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) else {
            return;
        };
        let record = Record {
            kind: DeclKind::Enumerator,
            name: token.id(),
            node: enumerator.id(),
            declarator: None,
            specifiers: None,
            conditional: self.regions.in_alternative(enumerator.text_range().start),
            redeclared: false,
        };
        let scope = self.scope_of(enumerator);
        self.add(record, Namespace::Ordinary, self.end(enumerator), scope);
    }

    fn tag(&mut self, spec: SyntaxNode<'a>) {
        let Some(token) = spec.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) else { return };
        let body = spec.child(MEMBER_LIST).or_else(|| spec.child(ENUMERATOR_LIST));
        if body.is_none() {
            self.tag_uses.push((spec, token));
            return;
        }
        let record = Record {
            kind: DeclKind::Tag,
            name: token.id(),
            node: spec.id(),
            declarator: None,
            specifiers: None,
            conditional: self.regions.in_alternative(spec.text_range().start),
            redeclared: false,
        };
        let scope = self.scope_of(spec);
        let id = self.add(record, Namespace::Tag, spec.id().0, scope);
        self.tag_refs.push((spec.id(), id));
    }

    fn label(&mut self, label: SyntaxNode<'a>) {
        let Some(token) = label.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) else { return };
        let Some(function) = label.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { return };
        let record = Record {
            kind: DeclKind::Label,
            name: token.id(),
            node: label.id(),
            declarator: None,
            specifiers: None,
            conditional: self.regions.in_alternative(label.text_range().start),
            redeclared: false,
        };
        self.add(record, Namespace::Label, function.id().0, function);
    }

    /// Hides the names given to a macro use in a block, which may declare them. At the top
    /// level, a macro use more often names a function, as `EXPORT_SYMBOL(f);` does.
    fn macro_use(&mut self, node: SyntaxNode<'a>) {
        if Self::at_file_scope(node) {
            return;
        }
        let scope = self.scope_of(node);
        let start = node.id().0;
        let mut names: Vec<&'a [u8]> = Vec::new();
        for inner in node.descendants() {
            let kind = inner.kind();
            let argument = inner
                .parent()
                .is_some_and(|p| p.kind() == ARG_LIST || p.kind() == PARAM_LIST || p.kind() == PARAM);
            if (kind == NAME_REF || kind == NAME) && argument || kind == MACRO_ARG || kind == MACRO_SPECIFIER
            {
                names.extend(inner.tokens().filter(|t| t.kind() == IDENT).map(tx0_syntax::SyntaxToken::text));
            }
            if kind == tx0_cpp::kind::TOKEN_TREE {
                names.extend(inner.tokens().filter(|t| t.kind() == IDENT).map(tx0_syntax::SyntaxToken::text));
            }
        }
        for name in names {
            self.hide(name, start, scope);
        }
    }

    /// Marks names declared more than once in one scope: the declarations of a name are
    /// sorted by scope, so that each scope's are next to each other. Overloaded functions do
    /// not count as declared twice.
    fn mark_redeclared(&mut self) {
        for visible in self.ordinary.values() {
            let mut known: Vec<&Visible> = visible.iter().filter(|v| v.decl != UNKNOWN).collect();
            known.sort_unstable_by_key(|v| v.scope);
            for group in known.chunk_by(|a, b| a.scope == b.scope) {
                if group.len() < 2 {
                    continue;
                }
                let functions =
                    group.iter().filter(|v| self.decls[v.decl as usize].kind == DeclKind::Function).count();
                let others = group.len() - functions;
                for v in group {
                    let function = self.decls[v.decl as usize].kind == DeclKind::Function;
                    if !function || others > 0 {
                        self.decls[v.decl as usize].redeclared = true;
                    }
                }
            }
        }
    }

    fn finish(mut self) -> Resolution {
        self.macros.sort_unstable();
        self.macros.dedup();
        let macros = std::mem::take(&mut self.macros);
        let is_macro = |name: &[u8]| macros.binary_search_by(|m| m.as_slice().cmp(name)).is_ok();

        self.mark_redeclared();

        // Each use resolves to the innermost declaration visible at it. The uses of a name are
        // visited in text order, and the declarations whose visibility has begun and not yet
        // ended are kept aside, so that the work grows with the number of uses and not with
        // their product with the declarations of the name.
        let mut order: Vec<usize> = (0..self.uses.len()).collect();
        order.sort_unstable_by(|&a, &b| {
            let (ua, ub) = (&self.uses[a], &self.uses[b]);
            ua.token.text().cmp(ub.token.text()).then(ua.node.cmp(&ub.node))
        });
        let mut refs = Vec::with_capacity(self.uses.len());
        let mut active: Vec<Visible> = Vec::new();
        for group in order.chunk_by(|&a, &b| self.uses[a].token.text() == self.uses[b].token.text()) {
            let name = self.uses[group[0]].token.text();
            if is_macro(name) {
                refs.extend(group.iter().map(|&u| (self.uses[u].token.id(), MACRO)));
                continue;
            }
            let Some(visible) = self.ordinary.get(name) else {
                refs.extend(group.iter().map(|&u| (self.uses[u].token.id(), UNKNOWN)));
                continue;
            };
            let mut sorted = visible.clone();
            sorted.sort_unstable_by_key(|v| v.start);
            active.clear();
            let mut next = 0;
            for &u in group {
                let node = self.uses[u].node;
                while next < sorted.len() && sorted[next].start <= node {
                    active.push(sorted[next]);
                    next += 1;
                }
                active.retain(|v| node < v.end);
                let target = active.iter().max_by_key(|v| (v.scope, v.start)).map_or(UNKNOWN, |v| v.decl);
                refs.push((self.uses[u].token.id(), target));
            }
        }
        for u in &self.label_uses {
            if let Some(target) = self.labels.get(u.token.text()).and_then(|v| innermost(v, u.node)) {
                refs.push((u.token.id(), target));
            }
        }
        refs.sort_unstable_by_key(|r| r.0);
        refs.dedup_by_key(|r| r.0);

        for (spec, token) in &self.tag_uses {
            if is_macro(token.text()) {
                continue;
            }
            let found = self.tags.get(token.text()).and_then(|v| innermost(v, spec.id().0));
            if let Some(target) = found.filter(|&t| t != UNKNOWN) {
                self.tag_refs.push((spec.id(), target));
            }
        }
        self.tag_refs.sort_unstable_by_key(|r| r.0);
        self.fields.sort_unstable_by_key(|f| f.0);

        let mut declared: Vec<Vec<u8>> = self.ordinary.keys().map(|k| k.to_vec()).collect();
        declared.sort_unstable();
        let mut functions: Vec<Vec<u8>> = Vec::new();
        for (name, visible) in &self.ordinary {
            let kinds =
                visible.iter().filter(|v| v.decl != UNKNOWN).map(|v| Some(self.decls[v.decl as usize].kind));
            let mut all_functions = true;
            let mut any = false;
            for kind in kinds {
                match kind {
                    Some(DeclKind::Function) => any = true,
                    _ => all_functions = false,
                }
            }
            if any && all_functions {
                functions.push(name.to_vec());
            }
        }
        functions.sort_unstable();

        Resolution {
            decls: self.decls,
            refs,
            fields: self.fields,
            tag_refs: self.tag_refs,
            macros,
            declared,
            functions,
            regions: self.regions,
        }
    }
}

#[derive(Clone, Copy)]
enum Namespace {
    Ordinary,
    Tag,
    Label,
}

/// The innermost declaration visible at a node: of those whose range holds it, the one in
/// the innermost scope, and of those in one scope the last.
fn innermost(visible: &[Visible], node: u32) -> Option<u32> {
    visible
        .iter()
        .filter(|v| v.start <= node && node < v.end)
        .max_by_key(|v| (v.scope, v.start))
        .map(|v| v.decl)
}

/// Whether a name is spelled as macros usually are: in capitals, digits and underscores,
/// with at least one letter.
fn looks_like_macro(name: &[u8]) -> bool {
    name.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
        && name.iter().any(u8::is_ascii_uppercase)
}

fn trim(bytes: &[u8]) -> &[u8] {
    let start = bytes.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(bytes.len());
    let end = bytes.iter().rposition(|b| !b.is_ascii_whitespace()).map_or(start, |e| e + 1);
    &bytes[start..end]
}
