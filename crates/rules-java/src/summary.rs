//! The summary of a Java file for the rules of the second phase.
//!
//! Recorded are the package, the imports, every class, interface, enum, record and
//! annotation type that other files can name (top-level and member types, not local or
//! anonymous classes) with its supertypes as written and its members, and the method calls
//! whose receiver has a type this file states: a variable declared with a class type,
//! `new T()`, `this`, `super`, a call without a receiver, or a type name. Each distinct call
//! is recorded once, at its first occurrence in its class.
//!
//! Types are recorded as written, without type arguments: `Map.Entry`, `java.util.List`,
//! `int[]`. A name that is a type parameter in scope is written with a leading `'`, so the
//! project view never mistakes it for a class. Members that a tool adds to a class are
//! invisible here; a class whose file imports Lombok or that carries one of its annotations
//! is marked, and rules treat its members as unknown.

use std::collections::HashMap;

use tx0_java::kind::{
    ABSTRACT_KW, ANNOTATION_TYPE_DECL, ARRAY_TYPE, CLASS_BODY, CLASS_DECL, CLASS_TYPE,
    COMPACT_CONSTRUCTOR_DECL, CONSTRUCTOR_DECL, DECLARATOR, DEFAULT_KW, DIMS, DOT3, ENUM_CONSTANT, ENUM_DECL,
    EXTENDS_CLAUSE, FIELD_DECL, FINAL_KW, IMPLEMENTS_CLAUSE, IMPORT_DECL, INTERFACE_DECL, METHOD_CALL,
    METHOD_DECL, MODIFIERS, MODULE_KW, NAME, NAME_REF, NAME_TOKENS, NEW_EXPR, PACKAGE_DECL, PRIMITIVE_TYPE,
    PRIVATE_KW, PROTECTED_KW, PUBLIC_KW, QUALIFIED_NAME, RECORD_COMPONENT, RECORD_DECL, RECORD_HEADER,
    SEALED_KW, STAR, STATIC_KW, SUPER_EXPR, THIS_EXPR, TRANSIENT_KW, TYPE_PARAM, TYPE_PARAMS, VAR_TYPE,
};
use tx0_java::kind::{
    ANNOTATION, ARRAY_ACCESS, ASSIGN_EXPR, CAST_EXPR, CONDITIONAL_EXPR, EXTENDS_KW, FIELD_ACCESS, IF_STMT,
    INSTANCEOF_EXPR, LOCAL_VAR_DECL, SUPER_KW, SYNCHRONIZED_KW, TYPE_ARGS, UNION_TYPE, WILDCARD,
};
use tx0_project::summary::{ExprKind, MemberKind, NewMember, RefKind, SuperKind, TypeKind, flag};
use tx0_project::{Builder, Family, NONE, Summary};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode};

use crate::decl;
use crate::scope::{Scopes, VarKind, Variable, type_child};
use crate::syntax::Call;

/// The kinds of the uses a Java summary records for the rules of the second phase, see
/// [`tx0_project::summary::Use`].
pub(crate) mod uses {
    /// `c.name(x)` for a lookup by value in a collection or map, such as `contains` or
    /// `get`: the expressions of `c` and `x`.
    pub(crate) const LOOKUP: u32 = 1;
    /// `out.writeObject(x)`: the expressions of `out` and `x`.
    pub(crate) const WRITE_OBJECT: u32 = 2;
    /// `new C<...>(args)` of a hashed or sorted collection named `name`: the expression of
    /// the instance creation, an expression whose type gives the type arguments (the
    /// creation itself, or for a diamond the declared type it is assigned to), then the
    /// arguments.
    pub(crate) const NEW_COLLECTION: u32 = 3;
}

/// The methods whose single argument is looked up by value.
const LOOKUPS: [&str; 7] =
    ["contains", "remove", "indexOf", "lastIndexOf", "containsKey", "containsValue", "get"];

/// The collections whose elements or keys are hashed or sorted, by simple name.
const COLLECTIONS: [&str; 11] = [
    "HashSet",
    "LinkedHashSet",
    "HashMap",
    "LinkedHashMap",
    "ConcurrentHashMap",
    "Hashtable",
    "TreeSet",
    "TreeMap",
    "PriorityQueue",
    "ConcurrentSkipListSet",
    "ConcurrentSkipListMap",
];

pub(crate) const TYPE_DECLS: [tx0_syntax::SyntaxKind; 5] =
    [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL, ANNOTATION_TYPE_DECL];

/// Annotations of Lombok that add members a class does not declare.
const LOMBOK: &[&str] = &[
    "Data",
    "Value",
    "Getter",
    "Setter",
    "Builder",
    "SuperBuilder",
    "Delegate",
    "EqualsAndHashCode",
    "ToString",
    "With",
    "Wither",
    "Accessors",
    "AllArgsConstructor",
    "NoArgsConstructor",
    "RequiredArgsConstructor",
    "ExtensionMethod",
    "UtilityClass",
    "FieldDefaults",
    "Slf4j",
    "Log",
    "Log4j",
    "Log4j2",
    "CommonsLog",
    "XSlf4j",
    "Flogger",
    "JBossLog",
    "CustomLog",
];

/// See the [module documentation](self).
pub(crate) fn summarize(cx: &Context<'_>) -> Summary {
    let tree = cx.tree();
    let root = tree.root();
    let package =
        root.child(PACKAGE_DECL).and_then(|p| p.child(QUALIFIED_NAME)).map(qualified).unwrap_or_default();
    let mut b = Builder::new(Family::Java, &package, cx.text());
    if !tree.errors().is_empty() {
        b.set_flags(flag::INCOMPLETE);
    }
    let test = cx.in_test_file();
    if test {
        b.set_flags(flag::TEST_FILE);
    }
    let mut lombok = false;
    for import in root.children().filter(|c| c.kind() == IMPORT_DECL) {
        if import.child_token(MODULE_KW).is_some() {
            continue;
        }
        let Some(name) = import.child(QUALIFIED_NAME) else { continue };
        let path = qualified(name);
        lombok |= path == "lombok" || path.starts_with("lombok.");
        let is_static = import.child_token(STATIC_KW).is_some();
        let on_demand = import.child_token(STAR).is_some();
        let mut flags = 0;
        if is_static {
            flags |= flag::IMPORT_STATIC;
        }
        let range = import.text_range();
        let anchor = b.anchor(range.start, range.end, "");
        if on_demand {
            b.import(&path, "*", "*", flags | flag::ON_DEMAND, anchor);
        } else {
            let last = path.rsplit('.').next().unwrap_or("").to_owned();
            b.import(&path, &last, &last, flags, anchor);
        }
    }

    let mut walker = Walker {
        cx,
        b,
        decls: HashMap::new(),
        lombok,
        methods: Vec::new(),
        names: Vec::new(),
        by_name: HashMap::new(),
        nodes: Vec::new(),
        symbols: Vec::new(),
        params: Vec::new(),
    };
    for top in root.children().filter(|c| TYPE_DECLS.contains(&c.kind())) {
        walker.type_decl(top, NONE, &[]);
    }
    walker.calls();
    crate::calls::record(tree, &mut walker.b, &walker.decls);
    if !test && cx.wants_flows() {
        crate::taint::add_flows(cx, &mut walker.b);
    }
    walker.b.finish()
}

struct Walker<'c, 'a> {
    cx: &'c Context<'a>,
    b: Builder,
    /// The summary index of each type declaration, by node.
    decls: HashMap<NodeId, u32>,
    lombok: bool,
    /// The methods each type declares: name, number of parameters, variable arity. Sorted
    /// by name once all types are walked.
    methods: Vec<Vec<(String, usize, bool)>>,
    /// The simple name of each type.
    names: Vec<String>,
    /// The type of each simple name that only one type has, `None` for the others; made
    /// once all types are walked.
    by_name: HashMap<String, Option<usize>>,
    /// The declaration of each type.
    nodes: Vec<NodeId>,
    /// The symbol of each type, as `Outer.Inner`.
    symbols: Vec<String>,
    /// The type parameters in scope in each type's body.
    params: Vec<Vec<Vec<u8>>>,
}

impl Walker<'_, '_> {
    /// An anchor at the name of a declaration in the type `t`, or at the type itself with
    /// `None`. Symbols are composed the way the pack names them: `Outer.Inner.member`.
    fn anchor_at(&mut self, decl: SyntaxNode<'_>, t: u32, member: Option<&str>) -> u32 {
        let target = decl.child(NAME).unwrap_or(decl);
        let range = target.text_range();
        let base = self.symbols.get(t as usize).map_or("", String::as_str);
        let symbol = match member {
            Some(m) => format!("{base}.{m}"),
            None => base.to_owned(),
        };
        self.b.anchor(range.start, range.end, &symbol)
    }

    #[allow(clippy::too_many_lines, reason = "one branch per kind of member")]
    fn type_decl(&mut self, node: SyntaxNode<'_>, outer: u32, outer_params: &[Vec<u8>]) {
        let kind = match node.kind() {
            k if k == CLASS_DECL => TypeKind::Class,
            k if k == INTERFACE_DECL => TypeKind::Interface,
            k if k == ENUM_DECL => TypeKind::Enum,
            k if k == RECORD_DECL => TypeKind::Record,
            _ => TypeKind::Annotation,
        };
        let Some(name) = decl::name(node) else { return };
        let name = String::from_utf8_lossy(name).into_owned();
        let in_interface = outer != NONE && outer_is_interface(node);
        let mut flags = modifier_flags(node);
        if in_interface {
            // Member types of interfaces are implicitly public and static.
            flags |= flag::PUBLIC | flag::STATIC;
        }
        if kind != TypeKind::Class {
            // Enums, records and interfaces nested in a class are implicitly static.
            flags |= if outer == NONE { 0 } else { flag::STATIC };
        }
        if self.lombok || has_lombok(node) {
            flags |= flag::GENERATED_MEMBERS;
        }
        let symbol = match self.symbols.get(outer as usize) {
            Some(o) => format!("{o}.{name}"),
            None => name.clone(),
        };
        let mut params: Vec<Vec<u8>> = outer_params.to_vec();
        params.extend(type_params(node));
        let t = self.b.type_count();
        self.symbols.push(symbol);
        self.methods.push(Vec::new());
        self.names.push(name.clone());
        self.nodes.push(node.id());
        self.params.push(params.clone());
        let anchor = self.anchor_at(node, t, None);
        let t = self.b.type_decl(&name, outer, kind, flags, anchor);
        self.decls.insert(node.id(), t);
        let own: Vec<String> =
            type_params(node).iter().map(|p| String::from_utf8_lossy(p).into_owned()).collect();
        if !own.is_empty() {
            self.b.type_params(t, &own.join(","));
        }

        // A type's own parameters are in scope in its supertypes and body; a static member
        // type does not see those of the types around it, but recording them as type
        // parameters only makes resolution more cautious.

        for clause in node.children().filter(|c| c.kind() == EXTENDS_CLAUSE || c.kind() == IMPLEMENTS_CLAUSE)
        {
            let super_kind = if clause.kind() == EXTENDS_CLAUSE && kind == TypeKind::Class {
                SuperKind::Extends
            } else {
                SuperKind::Implements
            };
            for ty in clause.children().filter(|c| c.kind() == CLASS_TYPE) {
                let written = written_type(ty, &params);
                let generic = generic_or_empty(ty, &params);
                self.b.supertype_generic(t, &written, super_kind, &generic);
            }
        }

        if kind == TypeKind::Record
            && let Some(header) = node.child(RECORD_HEADER)
        {
            for component in header.children().filter(|c| c.kind() == RECORD_COMPONENT) {
                let Some(cname) = decl::name(component) else { continue };
                let cname = String::from_utf8_lossy(cname).into_owned();
                let ty = type_child(component).map(|ty| written_type(ty, &params)).unwrap_or_default();
                let generic =
                    type_child(component).map(|ty| generic_or_empty(ty, &params)).unwrap_or_default();
                let anchor = self.anchor_at(component, t, Some(&cname));
                let field = NewMember {
                    name: &cname,
                    kind: MemberKind::Field,
                    flags: flag::PRIVATE | flag::FINAL | flag::IMPLICIT,
                    ty: &ty,
                    params: Vec::new(),
                    anchor,
                    generic: &generic,
                };
                self.b.member(t, &field);
                let accessor =
                    NewMember { kind: MemberKind::Method, flags: flag::PUBLIC | flag::IMPLICIT, ..field };
                self.b.member(t, &accessor);
            }
        }
        if kind == TypeKind::Enum {
            let anchor = self.anchor_at(node, t, None);
            let implicit = flag::PUBLIC | flag::STATIC | flag::IMPLICIT;
            let array = format!("{name}[]");
            let values = NewMember {
                name: "values",
                kind: MemberKind::Method,
                flags: implicit,
                ty: &array,
                params: Vec::new(),
                anchor,
                generic: "",
            };
            self.b.member(t, &values);
            let value_of =
                NewMember { name: "valueOf", ty: &name, params: vec!["String".to_owned()], ..values };
            self.b.member(t, &value_of);
        }

        let interface = kind == TypeKind::Interface || kind == TypeKind::Annotation;
        for member in decl::members(node) {
            let k = member.kind();
            if TYPE_DECLS.contains(&k) {
                self.type_decl(member, t, &params);
            } else if k == METHOD_DECL || k == CONSTRUCTOR_DECL || k == COMPACT_CONSTRUCTOR_DECL {
                self.method(t, member, interface, &params);
            } else if k == FIELD_DECL {
                let mut flags = modifier_flags(member);
                if interface {
                    flags |= flag::PUBLIC | flag::STATIC | flag::FINAL;
                }
                if has_lombok(member) {
                    self.b.add_type_flags(t, flag::GENERATED_MEMBERS);
                }
                if decl::annotated(member, "Deprecated") {
                    flags |= deprecation(member);
                }
                let ty = type_child(member).map(|ty| written_type(ty, &params)).unwrap_or_default();
                let generic = type_child(member).map(|ty| generic_or_empty(ty, &params)).unwrap_or_default();
                for declarator in member.children().filter(|c| c.kind() == DECLARATOR) {
                    let Some(fname) = decl::name(declarator) else { continue };
                    let fname = String::from_utf8_lossy(fname).into_owned();
                    let dims = declarator
                        .child(DIMS)
                        .map_or(0, |d| d.child_tokens().filter(|t| t.text() == b"[").count());
                    let ty = format!("{ty}{}", "[]".repeat(dims));
                    let generic = if generic.is_empty() {
                        String::new()
                    } else {
                        format!("{generic}{}", "[]".repeat(dims))
                    };
                    let anchor = self.anchor_at(declarator, t, Some(&fname));
                    let field = NewMember {
                        name: &fname,
                        kind: MemberKind::Field,
                        flags,
                        ty: &ty,
                        params: Vec::new(),
                        anchor,
                        generic: &generic,
                    };
                    self.b.member(t, &field);
                }
            } else if k == ENUM_CONSTANT {
                if member.child(CLASS_BODY).is_some() {
                    self.b.add_type_flags(t, flag::CONSTANT_BODIES);
                }
                let Some(cname) = decl::name(member) else { continue };
                let cname = String::from_utf8_lossy(cname).into_owned();
                let anchor = self.anchor_at(member, t, Some(&cname));
                let constant = NewMember {
                    name: &cname,
                    kind: MemberKind::EnumConstant,
                    flags: flag::PUBLIC | flag::STATIC | flag::FINAL,
                    ty: &name,
                    params: Vec::new(),
                    anchor,
                    generic: "",
                };
                self.b.member(t, &constant);
            }
        }
    }

    fn method(&mut self, t: u32, method: SyntaxNode<'_>, interface: bool, outer_params: &[Vec<u8>]) {
        let Some(name) = decl::name(method) else { return };
        let name = String::from_utf8_lossy(name).into_owned();
        let mut params: Vec<Vec<u8>> = outer_params.to_vec();
        params.extend(type_params(method));
        let mut flags = modifier_flags(method);
        let has_body = decl::body(method).is_some();
        let kind = if method.kind() == METHOD_DECL { MemberKind::Method } else { MemberKind::Constructor };
        if interface && kind == MemberKind::Method {
            if flags & flag::PRIVATE == 0 {
                flags |= flag::PUBLIC;
            }
            if decl::has_modifier(method, DEFAULT_KW) {
                flags |= flag::DEFAULT;
            } else if !has_body && flags & flag::STATIC == 0 {
                flags |= flag::ABSTRACT;
            }
        }
        if decl::annotated(method, "Override") {
            flags |= flag::OVERRIDE;
        }
        if decl::annotated(method, "Deprecated") {
            flags |= deprecation(method);
        }
        let declared = decl::parameters(method);
        if declared.last().is_some_and(|p| p.child_tokens().any(|t| t.kind() == DOT3)) {
            flags |= flag::VARARGS;
        }
        if let Some(body) = decl::body(method)
            && calls_super(body, name.as_bytes())
        {
            flags |= flag::CALLS_SUPER;
        }
        let ty = if kind == MemberKind::Method {
            decl::return_type(method).map(|ty| written_type(ty, &params)).unwrap_or_default()
        } else {
            String::new()
        };
        let generic = if kind == MemberKind::Method {
            decl::return_type(method).map(|ty| generic_or_empty(ty, &params)).unwrap_or_default()
        } else {
            String::new()
        };
        let param_types: Vec<String> = declared
            .iter()
            .map(|p| {
                let base = type_child(*p).map(|ty| written_type(ty, &params)).unwrap_or_default();
                let dims = p.child(DIMS).map_or(0, |d| d.child_tokens().filter(|t| t.text() == b"[").count());
                let varargs = usize::from(p.child_tokens().any(|t| t.kind() == DOT3));
                format!("{base}{}", "[]".repeat(dims + varargs))
            })
            .collect();
        let anchor = self.anchor_at(method, t, Some(&name));
        if kind == MemberKind::Method
            && let Some(own) = self.methods.get_mut(t as usize)
        {
            own.push((name.clone(), param_types.len(), flags & flag::VARARGS != 0));
        }
        self.b.member(
            t,
            &NewMember { name: &name, kind, flags, ty: &ty, params: param_types, anchor, generic: &generic },
        );
    }

    /// The calls whose receiver this file gives a type to, in the bodies of the members of
    /// every recorded type. Bodies of anonymous and local classes and of enum constants are
    /// left out: names in them can refer to members this file does not record.
    fn calls(&mut self) {
        for methods in &mut self.methods {
            methods.sort_by(|a, b| a.0.cmp(&b.0));
        }
        for (t, name) in self.names.iter().enumerate() {
            self.by_name.entry(name.clone()).and_modify(|only| *only = None).or_insert(Some(t));
        }
        let scopes = Scopes::of(self.cx);
        let tree = self.cx.tree();
        let mut seen = std::collections::HashSet::new();
        for t in 0..self.nodes.len() {
            let ctx = u32::try_from(t).unwrap_or(NONE);
            let node = tree.node(self.nodes[t]);
            for member in decl::members(node) {
                let k = member.kind();
                if TYPE_DECLS.contains(&k) {
                    continue;
                }
                let mut params = self.params[t].clone();
                params.extend(type_params(member));
                let symbol = match decl::name(member) {
                    Some(n) if k != FIELD_DECL => {
                        format!("{}.{}", self.symbols[t], String::from_utf8_lossy(n))
                    }
                    _ => self.symbols[t].clone(),
                };
                if k == FIELD_DECL {
                    for declarator in member.children().filter(|c| c.kind() == DECLARATOR) {
                        let name = decl::name(declarator).map(String::from_utf8_lossy).unwrap_or_default();
                        let symbol = format!("{}.{name}", self.symbols[t]);
                        self.calls_in(declarator, ctx, &params, &symbol, &scopes, &mut seen);
                    }
                } else {
                    self.calls_in(member, ctx, &params, &symbol, &scopes, &mut seen);
                }
            }
        }
    }

    fn calls_in(
        &mut self,
        root: SyntaxNode<'_>,
        ctx: u32,
        params: &[Vec<u8>],
        symbol: &str,
        scopes: &Scopes<'_>,
        seen: &mut std::collections::HashSet<(u32, u32, String, String, u32)>,
    ) {
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            let k = node.kind();
            if TYPE_DECLS.contains(&k) && node != root {
                continue;
            }
            let anonymous = (k == NEW_EXPR || k == ENUM_CONSTANT) && node.child(CLASS_BODY).is_some();
            let first = stack.len();
            stack.extend(node.children().filter(|c| !(anonymous && c.kind() == CLASS_BODY)));
            stack[first..].reverse();
            if k == METHOD_CALL {
                self.call(node, ctx, params, symbol, scopes, seen);
                self.call_use(node, ctx, params, symbol, scopes);
            } else if k == NEW_EXPR {
                self.new_use(node, ctx, params, symbol, scopes);
            }
        }
    }

    /// Records a lookup by value or a `writeObject` call for the second phase.
    fn call_use(
        &mut self,
        node: SyntaxNode<'_>,
        ctx: u32,
        params: &[Vec<u8>],
        symbol: &str,
        scopes: &Scopes<'_>,
    ) {
        let Some(call) = Call::of(node) else { return };
        let (Some(receiver), 1) = (call.receiver, call.arg_count()) else { return };
        let Some(arg) = call.arguments().next() else { return };
        let Ok(name) = std::str::from_utf8(call.name.text()) else { return };
        let kind = if LOOKUPS.contains(&name) {
            // An index into a list, or a key of a type the file states, is settled in the first
            // phase where it can be.
            if name == "get"
                && crate::types::type_of(scopes, arg).is_some_and(crate::types::Type::is_int_like)
            {
                return;
            }
            uses::LOOKUP
        } else if name == "writeObject" {
            if guarded_by_instanceof(node) {
                return;
            }
            uses::WRITE_OBJECT
        } else {
            return;
        };
        let r = self.expr_of(receiver, ctx, params, scopes, 0);
        let a = self.expr_of(arg, ctx, params, scopes, 0);
        let range = call.name.text_range();
        let anchor = self.b.anchor(range.start, range.end, symbol);
        self.b.use_of(kind, ctx, name, &[r, a], anchor);
    }

    /// Records the creation of a hashed or sorted collection for the second phase.
    fn new_use(
        &mut self,
        node: SyntaxNode<'_>,
        ctx: u32,
        params: &[Vec<u8>],
        symbol: &str,
        scopes: &Scopes<'_>,
    ) {
        let Some(ty) = node.child(CLASS_TYPE) else { return };
        if node.child(CLASS_BODY).is_some()
            || node.first_child().is_some_and(|c| c.kind() != CLASS_TYPE && c.kind() != TYPE_ARGS)
        {
            return;
        }
        let Some(simple) = ty.child_tokens().filter(|t| NAME_TOKENS.contains(t.kind())).last() else {
            return;
        };
        let Ok(simple) = std::str::from_utf8(simple.text()) else { return };
        if !COLLECTIONS.contains(&simple) {
            return;
        }
        let diamond =
            ty.children().filter(|c| c.kind() == TYPE_ARGS).last().is_some_and(|a| a.first_child().is_none());
        let created = self.expr_of(node, ctx, params, scopes, 0);
        let source = if !diamond {
            created
        } else if let Some(target) = assigned_type(node) {
            let text = written_generic(target, params);
            self.b.expr(ExprKind::Typed, ctx, NONE, &text, &[])
        } else if let Some(lhs) =
            node.parent().filter(|p| p.kind() == ASSIGN_EXPR).and_then(SyntaxNode::first_child)
        {
            self.expr_of(lhs, ctx, params, scopes, 0)
        } else {
            return;
        };
        let mut exprs = vec![created, source];
        if let Some(args) = node.child(tx0_java::kind::ARG_LIST) {
            for a in args.children() {
                exprs.push(self.expr_of(a, ctx, params, scopes, 0));
            }
        }
        let range = ty.text_range();
        let anchor = self.b.anchor(range.start, range.end, symbol);
        self.b.use_of(uses::NEW_COLLECTION, ctx, simple, &exprs, anchor);
    }

    /// An expression in the form the second phase types it, see [`ExprKind`].
    fn expr_of(
        &mut self,
        node: SyntaxNode<'_>,
        ctx: u32,
        params: &[Vec<u8>],
        scopes: &Scopes<'_>,
        depth: u32,
    ) -> u32 {
        let node = crate::syntax::unparen(node);
        let unknown = |b: &mut Builder| b.expr(ExprKind::Unknown, ctx, NONE, "", &[]);
        if depth > 16 {
            return unknown(&mut self.b);
        }
        let k = node.kind();
        if k == NAME_REF {
            if let Some(var) = scopes.variable_of(node) {
                return self.variable_expr(var, ctx, params, scopes, depth);
            }
            let text = String::from_utf8_lossy(node.text()).into_owned();
            if params.iter().any(|p| p.as_slice() == node.text()) {
                return unknown(&mut self.b);
            }
            let kind = if looks_like_type(node.text()) { ExprKind::TypeName } else { ExprKind::Name };
            return self.b.expr(kind, ctx, NONE, &text, &[]);
        }
        if k == THIS_EXPR {
            return if node.first_child().is_none() {
                self.b.expr(ExprKind::This, ctx, NONE, "", &[])
            } else {
                unknown(&mut self.b)
            };
        }
        if k == SUPER_EXPR {
            return if node.first_child().is_none() {
                self.b.expr(ExprKind::Super, ctx, NONE, "", &[])
            } else {
                unknown(&mut self.b)
            };
        }
        if k == FIELD_ACCESS {
            let Some(base) = node.first_child() else { return unknown(&mut self.b) };
            let Some(name) = node.child_tokens().filter(|t| NAME_TOKENS.contains(t.kind())).last() else {
                return unknown(&mut self.b);
            };
            if let Some(path) = qualified_type_path(node, scopes) {
                return self.b.expr(ExprKind::TypeName, ctx, NONE, &path, &[]);
            }
            let a = self.expr_of(base, ctx, params, scopes, depth + 1);
            let name = String::from_utf8_lossy(name.text()).into_owned();
            return self.b.expr(ExprKind::Field, ctx, a, &name, &[]);
        }
        if k == METHOD_CALL {
            let Some(call) = Call::of(node) else { return unknown(&mut self.b) };
            if !NAME_TOKENS.contains(call.name.kind()) {
                return unknown(&mut self.b);
            }
            let a = match call.receiver {
                None => NONE,
                Some(r) => self.expr_of(r, ctx, params, scopes, depth + 1),
            };
            let args: Vec<u32> =
                call.arguments().map(|x| self.expr_of(x, ctx, params, scopes, depth + 1)).collect();
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            return self.b.expr(ExprKind::Call, ctx, a, &name, &args);
        }
        if k == NEW_EXPR {
            let Some(ty) = node.child(CLASS_TYPE) else { return unknown(&mut self.b) };
            if node.first_child().is_some_and(|c| c.kind() != CLASS_TYPE && c.kind() != TYPE_ARGS) {
                return unknown(&mut self.b);
            }
            let text = written_generic(ty, params);
            let args: Vec<u32> = node
                .child(tx0_java::kind::ARG_LIST)
                .map(|l| l.children().map(|x| self.expr_of(x, ctx, params, scopes, depth + 1)).collect())
                .unwrap_or_default();
            return self.b.expr(ExprKind::New, ctx, NONE, &text, &args);
        }
        if k == CAST_EXPR {
            if let Some(ty) = node.children().find(|c| is_type_node(c.kind())) {
                let text = written_generic(ty, params);
                return self.b.expr(ExprKind::Typed, ctx, NONE, &text, &[]);
            }
            return unknown(&mut self.b);
        }
        if k == ARRAY_ACCESS {
            let Some(base) = node.first_child() else { return unknown(&mut self.b) };
            let a = self.expr_of(base, ctx, params, scopes, depth + 1);
            return self.b.expr(ExprKind::Element, ctx, a, "", &[]);
        }
        match crate::types::type_of(scopes, node) {
            Some(crate::types::Type::Null) => self.b.expr(ExprKind::Typed, ctx, NONE, "null", &[]),
            Some(crate::types::Type::Class(q)) => self.b.expr(ExprKind::Typed, ctx, NONE, q, &[]),
            Some(t) if t.is_numeric() || t == crate::types::Type::Boolean => {
                self.b.expr(ExprKind::Typed, ctx, NONE, primitive_name(t), &[])
            }
            _ => unknown(&mut self.b),
        }
    }

    fn variable_expr(
        &mut self,
        var: Variable<'_>,
        ctx: u32,
        params: &[Vec<u8>],
        scopes: &Scopes<'_>,
        depth: u32,
    ) -> u32 {
        let unknown = |b: &mut Builder| b.expr(ExprKind::Unknown, ctx, NONE, "", &[]);
        if var.kind == VarKind::EnumConstant {
            let name = String::from_utf8_lossy(var.name.text()).into_owned();
            return self.b.expr(ExprKind::Name, ctx, NONE, &name, &[]);
        }
        let Some(ty) = var.ty else { return unknown(&mut self.b) };
        if ty.kind() == UNION_TYPE {
            return unknown(&mut self.b);
        }
        if ty.kind() == VAR_TYPE {
            let in_foreach = var
                .node
                .parent()
                .and_then(SyntaxNode::parent)
                .is_some_and(|p| p.kind() == tx0_java::kind::FOREACH_STMT);
            if in_foreach || var.node.kind() != DECLARATOR {
                return unknown(&mut self.b);
            }
            let Some(init) = initializer(var.node) else { return unknown(&mut self.b) };
            return self.expr_of(init, ctx, params, scopes, depth + 1);
        }
        let mut text = written_generic(ty, params);
        if var.array {
            text.push_str("[]");
        }
        self.b.expr(ExprKind::Typed, ctx, NONE, &text, &[])
    }

    fn call(
        &mut self,
        call_node: SyntaxNode<'_>,
        ctx: u32,
        params: &[Vec<u8>],
        symbol: &str,
        scopes: &Scopes<'_>,
        seen: &mut std::collections::HashSet<(u32, u32, String, String, u32)>,
    ) {
        let Some(call) = Call::of(call_node) else { return };
        if !NAME_TOKENS.contains(call.name.kind()) {
            return;
        }
        let name = String::from_utf8_lossy(call.name.text()).into_owned();
        let arity = u32::try_from(call.arg_count()).unwrap_or(u32::MAX);
        let (kind, owner) = match call.receiver.map(crate::syntax::unparen) {
            None => (RefKind::LocalCall, String::new()),
            Some(r) if r.kind() == THIS_EXPR && r.first_child().is_none() => {
                (RefKind::LocalCall, "this".to_owned())
            }
            Some(r) if r.kind() == SUPER_EXPR && r.first_child().is_none() => {
                (RefKind::SuperCall, String::new())
            }
            Some(r) => {
                if let Some(ty) = crate::types::class_type_of(scopes, r) {
                    let written = written_type(ty, params);
                    if written.starts_with('\'') {
                        return;
                    }
                    (RefKind::Call, written)
                } else if r.kind() == NAME_REF && looks_like_type(r.text()) && scopes.variable_of(r).is_none()
                {
                    if params.iter().any(|p| p.as_slice() == r.text()) {
                        return;
                    }
                    (RefKind::StaticCall, String::from_utf8_lossy(r.text()).into_owned())
                } else {
                    return;
                }
            }
        };
        // A call of a method every object has, a call this file shows to be declared, and a
        // repeat of a call already recorded add nothing for the second phase.
        if crate::hierarchy::OBJECT_METHODS.contains(&(name.as_str(), arity as usize))
            || self.declared_here(kind, ctx, &owner, &name, arity as usize)
            || !seen.insert((kind as u32, ctx, owner.clone(), name.clone(), arity))
        {
            return;
        }
        let range = call.name.text_range();
        let anchor = self.b.anchor(range.start, range.end, symbol);
        self.b.reference(kind, ctx, &owner, &name, arity, anchor);
    }
}

impl Walker<'_, '_> {
    /// Whether a call certainly finds its method in a type of this file, so that the second
    /// phase has nothing to check: a call without a receiver or on `this` of a method its
    /// class declares, or a call on a type this file declares once.
    fn declared_here(&self, kind: RefKind, ctx: u32, owner: &str, name: &str, arity: usize) -> bool {
        let declares = |t: usize| {
            self.methods.get(t).is_some_and(|ms| {
                let from = ms.partition_point(|(n, ..)| n.as_str() < name);
                ms[from..]
                    .iter()
                    .take_while(|(n, ..)| n == name)
                    .any(|(_, a, varargs)| *a == arity || (*varargs && arity + 1 >= *a))
            })
        };
        match kind {
            RefKind::LocalCall => declares(ctx as usize),
            RefKind::Call | RefKind::StaticCall if !owner.contains('.') => {
                self.by_name.get(owner).copied().flatten().is_some_and(declares)
            }
            _ => false,
        }
    }
}

fn outer_is_interface(node: SyntaxNode<'_>) -> bool {
    decl::owner_type(node).is_some_and(|o| o.kind() == INTERFACE_DECL || o.kind() == ANNOTATION_TYPE_DECL)
}

/// A simple name that is written like a type: an upper-case letter first and a lower-case
/// letter somewhere, as `Objects` but not `MAX` or `logger`.
fn looks_like_type(text: &[u8]) -> bool {
    text.first().is_some_and(u8::is_ascii_uppercase) && text.iter().any(u8::is_ascii_lowercase)
}

/// The names of the type parameters a class or method declares.
pub(crate) fn type_params(decl: SyntaxNode<'_>) -> Vec<Vec<u8>> {
    decl.child(TYPE_PARAMS)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|p| p.kind() == TYPE_PARAM)
        .filter_map(|p| p.child(NAME))
        .map(|n| n.text().to_vec())
        .collect()
}

/// A type as written, without annotations and type arguments: `Map.Entry`, `int[]`, `var`,
/// and `'T` for a type parameter in scope.
pub(crate) fn written_type(ty: SyntaxNode<'_>, params: &[Vec<u8>]) -> String {
    let kind = ty.kind();
    if kind == PRIMITIVE_TYPE {
        return ty.last_token().map(|t| String::from_utf8_lossy(t.text()).into_owned()).unwrap_or_default();
    }
    if kind == ARRAY_TYPE {
        let inner = ty.first_child().map(|c| written_type(c, params)).unwrap_or_default();
        let dims = ty.child(DIMS).map_or(1, |d| d.child_tokens().filter(|t| t.text() == b"[").count().max(1));
        return format!("{inner}{}", "[]".repeat(dims));
    }
    if kind == VAR_TYPE {
        return "var".to_owned();
    }
    if kind != CLASS_TYPE {
        return String::new();
    }
    let parts: Vec<&[u8]> = ty
        .child_tokens()
        .filter(|t| NAME_TOKENS.contains(t.kind()))
        .map(tx0_syntax::SyntaxToken::text)
        .collect();
    let mut out = String::new();
    if parts.first().is_some_and(|first| params.iter().any(|p| p.as_slice() == *first)) {
        out.push('\'');
    }
    out.push_str(&String::from_utf8_lossy(&parts.join(&b'.')));
    out
}

fn qualified(name: SyntaxNode<'_>) -> String {
    let parts: Vec<&[u8]> =
        name.tokens().filter(|t| NAME_TOKENS.contains(t.kind())).map(tx0_syntax::SyntaxToken::text).collect();
    String::from_utf8_lossy(&parts.join(&b'.')).into_owned()
}

/// Whether a node is inside a branch of an `if` or `?:` whose condition tests a type with
/// `instanceof`, as code does before writing an object that may not be serializable.
fn guarded_by_instanceof(node: SyntaxNode<'_>) -> bool {
    node.ancestors().take_while(|a| !TYPE_DECLS.contains(&a.kind())).any(|a| {
        (a.kind() == IF_STMT || a.kind() == CONDITIONAL_EXPR)
            && a.first_child().is_some_and(|c| c.descendants().any(|d| d.kind() == INSTANCEOF_EXPR))
    })
}

/// [`written_generic`] when the type has type arguments, otherwise empty.
fn generic_or_empty(ty: SyntaxNode<'_>, params: &[Vec<u8>]) -> String {
    if ty.descendants().any(|d| d.kind() == TYPE_ARGS) { written_generic(ty, params) } else { String::new() }
}

/// A type as written with its type arguments: `Map<String,List<'T>>`, `int[]`,
/// `? extends Number`, and `'T` for a type parameter in scope. A member type of a
/// parameterized type keeps only the arguments of its last part.
pub(crate) fn written_generic(ty: SyntaxNode<'_>, params: &[Vec<u8>]) -> String {
    let kind = ty.kind();
    if kind == WILDCARD {
        let bound = ty.children().find(|c| is_type_node(c.kind()));
        let extends = ty.child_tokens().any(|t| t.kind() == EXTENDS_KW);
        let sup = ty.child_tokens().any(|t| t.kind() == SUPER_KW);
        return match bound {
            Some(b) if extends => format!("? extends {}", written_generic(b, params)),
            Some(b) if sup => format!("? super {}", written_generic(b, params)),
            _ => "?".to_owned(),
        };
    }
    if kind == ARRAY_TYPE {
        let inner = ty.first_child().map(|c| written_generic(c, params)).unwrap_or_default();
        let dims = ty.child(DIMS).map_or(1, |d| d.child_tokens().filter(|t| t.text() == b"[").count().max(1));
        return format!("{inner}{}", "[]".repeat(dims));
    }
    if kind != CLASS_TYPE {
        return written_type(ty, params);
    }
    let mut out = written_type(ty, params);
    let last_name =
        ty.child_tokens().filter(|t| NAME_TOKENS.contains(t.kind())).last().map_or(0, |t| t.text_range().end);
    if let Some(args) = ty.children().filter(|c| c.kind() == TYPE_ARGS).last()
        && args.text_range().start >= last_name
    {
        let parts: Vec<String> =
            args.children().filter(|c| c.kind() != ANNOTATION).map(|c| written_generic(c, params)).collect();
        out.push('<');
        out.push_str(&parts.join(","));
        out.push('>');
    }
    out
}

fn is_type_node(kind: tx0_syntax::SyntaxKind) -> bool {
    kind == CLASS_TYPE || kind == ARRAY_TYPE || kind == PRIMITIVE_TYPE || kind == WILDCARD
}

fn primitive_name(t: crate::types::Type) -> &'static str {
    use crate::types::Type;
    match t {
        Type::Boolean => "boolean",
        Type::Byte => "byte",
        Type::Short => "short",
        Type::Char => "char",
        Type::Int => "int",
        Type::Long => "long",
        Type::Float => "float",
        _ => "double",
    }
}

/// The initializer of a declarator.
fn initializer(declarator: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut after_eq = false;
    declarator.elements().find_map(|e| match e {
        tx0_syntax::Element::Token(t) if t.kind() == tx0_java::kind::EQ => {
            after_eq = true;
            None
        }
        tx0_syntax::Element::Node(n) if after_eq => Some(n),
        _ => None,
    })
}

/// The declared type of the field or local variable an expression initializes.
fn assigned_type(expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let declarator = expr.parent().filter(|p| p.kind() == DECLARATOR)?;
    if declarator.child(DIMS).is_some() {
        return None;
    }
    let holder = declarator.parent().filter(|h| h.kind() == FIELD_DECL || h.kind() == LOCAL_VAR_DECL)?;
    type_child(holder).filter(|t| t.kind() == CLASS_TYPE)
}

/// The text of a field access that names a type by its package, as `java.util.Collections`:
/// names that start with a lower-case letter and are no variables, then type-like names.
fn qualified_type_path(node: SyntaxNode<'_>, scopes: &Scopes<'_>) -> Option<String> {
    let mut parts = Vec::new();
    let mut at = node;
    loop {
        if at.kind() == FIELD_ACCESS {
            let name = at.child_tokens().filter(|t| NAME_TOKENS.contains(t.kind())).last()?;
            parts.push(name.text().to_vec());
            at = at.first_child()?;
        } else if at.kind() == NAME_REF {
            if scopes.variable_of(at).is_some() {
                return None;
            }
            parts.push(at.text().to_vec());
            break;
        } else {
            return None;
        }
    }
    parts.reverse();
    let first_lower = parts.first()?.first().is_some_and(u8::is_ascii_lowercase);
    let last_type = parts.last().is_some_and(|p| looks_like_type(p));
    let packages = parts.iter().take_while(|p| p.first().is_some_and(u8::is_ascii_lowercase)).count();
    if !first_lower || !last_type || packages < 2 {
        return None;
    }
    Some(String::from_utf8_lossy(&parts.join(&b'.')).into_owned())
}

/// The flags of a `@Deprecated` declaration.
fn deprecation(decl: SyntaxNode<'_>) -> u32 {
    let removal = decl.child(MODIFIERS).is_some_and(|m| {
        m.children().filter(|a| a.kind() == ANNOTATION).any(|a| {
            let text = String::from_utf8_lossy(a.text()).into_owned();
            text.contains("Deprecated") && text.contains("forRemoval") && text.contains("true")
        })
    });
    flag::DEPRECATED | if removal { flag::FOR_REMOVAL } else { 0 }
}

fn modifier_flags(decl: SyntaxNode<'_>) -> u32 {
    let Some(modifiers) = decl.child(MODIFIERS) else { return 0 };
    let mut flags = 0;
    for t in modifiers.child_tokens() {
        flags |= match t.kind() {
            k if k == PUBLIC_KW => flag::PUBLIC,
            k if k == PROTECTED_KW => flag::PROTECTED,
            k if k == PRIVATE_KW => flag::PRIVATE,
            k if k == STATIC_KW => flag::STATIC,
            k if k == ABSTRACT_KW => flag::ABSTRACT,
            k if k == FINAL_KW => flag::FINAL,
            k if k == SEALED_KW => flag::SEALED,
            k if k == TRANSIENT_KW => flag::TRANSIENT,
            k if k == SYNCHRONIZED_KW => flag::SYNCHRONIZED,
            _ => 0,
        };
    }
    flags
}

fn has_lombok(decl: SyntaxNode<'_>) -> bool {
    decl::annotations(decl).any(|a| LOMBOK.iter().any(|l| l.as_bytes() == a))
        || decl.child(MODIFIERS).is_some_and(|m| m.tokens().any(|t| t.text() == b"lombok"))
}

/// Whether a body calls `super.name(...)`.
fn calls_super(body: SyntaxNode<'_>, name: &[u8]) -> bool {
    body.descendants().filter(|n| n.kind() == METHOD_CALL).filter_map(Call::of).any(|c| {
        c.name.text() == name
            && c.receiver.is_some_and(|r| r.kind() == SUPER_EXPR && r.first_child().is_none())
    })
}
