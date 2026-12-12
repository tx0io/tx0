//! Taint analysis for Java: the models, what the analysis needs to know about Java code,
//! the flow records in the summary of a file, and how calls find their targets in other
//! files.
//!
//! Types are simple names as written, `HttpServletRequest`, `Statement`, without packages
//! or type arguments, which is how models name them. A value has a type when it is a
//! parameter, a local variable or a field of the class declared with one, an object made
//! with `new`, or the result of a call that a model gives a type.
//!
//! Parameters carry input when their type is one of the request types of the models, or
//! when they have an annotation that binds them to the request, such as `@RequestParam`,
//! unless their type is a number, a boolean, a date or another type whose values cannot
//! carry text of the attacker's choosing. Parameters of request handlers carry input
//! without an annotation too: a `String` of a Spring controller method, which Spring binds
//! to the request parameter of its name, and the body of a JAX-RS resource method.
//!
//! Records are keyed by the qualified class, the method and its number of parameters,
//! `com.example.UserDao#find/1`. Calls resolve through the project view: a call without a
//! receiver to the class, the classes around it and its supertypes; a call on a receiver of
//! a declared type to that type, its supertypes and its subtypes, which covers interfaces
//! with implementations in the project.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use tx0_ir::{BodyKind, Span};
use tx0_java::kind::{
    ANNOTATION, ARRAY_TYPE, CLASS_TYPE, IDENT, PARAM, PARAM_LIST, PRIMITIVE_TYPE, QUALIFIED_NAME,
};
use tx0_project::{Builder, ProjectContext, Resolved, Summary, TypeId};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxToken};
use tx0_taint::{Kinds, Lang, Models, Resolve, Target};

use crate::lower::Lowered;
use crate::scope::{Scopes, VarKind, this_class, type_child};

/// The models shipped for Java.
pub(crate) fn models() -> &'static Models {
    static MODELS: OnceLock<Models> = OnceLock::new();
    MODELS.get_or_init(|| {
        Models::parse(&[include_str!("../models/jdk.txt"), include_str!("../models/frameworks.txt")])
            .unwrap_or_else(|(file, e)| panic!("Java model file {file}: {e}"))
    })
}

/// Types whose values cannot carry text of the attacker's choosing.
const CLOSED_TYPES: &[&str] = &[
    "int",
    "long",
    "short",
    "byte",
    "char",
    "double",
    "float",
    "boolean",
    "Integer",
    "Long",
    "Short",
    "Byte",
    "Character",
    "Double",
    "Float",
    "Boolean",
    "BigDecimal",
    "BigInteger",
    "UUID",
    "LocalDate",
    "LocalDateTime",
    "LocalTime",
    "Instant",
    "OffsetDateTime",
    "ZonedDateTime",
    "Date",
    "Duration",
    "Number",
    "Pageable",
    "Sort",
    "Locale",
    "Principal",
    "Authentication",
    "HttpSession",
    "Model",
    "ModelMap",
    "BindingResult",
    "Errors",
    "HttpServletResponse",
    "ServletResponse",
];

/// The simple name of a type node: the last identifier of a class type, without type
/// arguments; primitive types by their keyword; nothing for arrays.
fn simple_type(node: SyntaxNode<'_>) -> Option<String> {
    if node.kind() == PRIMITIVE_TYPE {
        return node.last_token().map(|t| String::from_utf8_lossy(t.text()).into_owned());
    }
    if node.kind() == ARRAY_TYPE {
        return None;
    }
    if node.kind() != CLASS_TYPE {
        return None;
    }
    node.child_tokens()
        .filter(|t| t.kind() == IDENT)
        .last()
        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
}

/// The last segment of a type written as text, without type arguments or array brackets.
fn simple_written(written: &str) -> Option<String> {
    let base = written.split('<').next().unwrap_or(written).trim();
    if base.ends_with(']') {
        return None;
    }
    let last = base.rsplit('.').next().unwrap_or(base);
    (!last.is_empty()).then(|| last.to_owned())
}

fn annotations(param: SyntaxNode<'_>) -> Vec<String> {
    param
        .descendants()
        .filter(|n| n.kind() == ANNOTATION)
        .filter_map(|a| a.child(QUALIFIED_NAME))
        .filter_map(SyntaxNode::last_token)
        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
        .collect()
}

/// The kind of request handler a method is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Handler {
    /// A method with a mapping annotation in a `@Controller` or `@RestController` class.
    Spring,
    /// A JAX-RS resource method, annotated with its HTTP method.
    JaxRs,
}

const SPRING_MAPPINGS: &[&[u8]] =
    &[b"RequestMapping", b"GetMapping", b"PostMapping", b"PutMapping", b"DeleteMapping", b"PatchMapping"];
const SPRING_CONTROLLERS: &[&[u8]] = &[b"Controller", b"RestController"];
const JAXRS_METHODS: &[&[u8]] = &[b"GET", b"POST", b"PUT", b"DELETE", b"PATCH", b"HEAD", b"OPTIONS"];

/// Annotations that check a parameter without binding it, so that the parameter is still
/// bound as one without annotations.
const CHECKS: &[&str] = &["Valid", "Validated", "NotNull", "NotBlank", "NotEmpty", "Nonnull", "Nullable"];

/// Which kind of request handler a method is, if any.
fn handler(method: SyntaxNode<'_>) -> Option<Handler> {
    let has =
        |decl: SyntaxNode<'_>, names: &[&[u8]]| crate::decl::annotations(decl).any(|a| names.contains(&a));
    if has(method, JAXRS_METHODS) {
        return Some(Handler::JaxRs);
    }
    (has(method, SPRING_MAPPINGS) && this_class(method).is_some_and(|c| has(c, SPRING_CONTROLLERS)))
        .then_some(Handler::Spring)
}

/// Whether a handler parameter without a binding annotation carries the request: Spring
/// binds a `String` or `String[]` to the request parameter of its name, and JAX-RS passes
/// the body of the request as `String`, `byte[]`, `InputStream` or `Reader`. Other types
/// are objects the framework fills or injects, such as `Model` or `Principal`.
fn bound_without_annotation(param: SyntaxNode<'_>, handler: Handler) -> bool {
    if annotations(param).iter().any(|a| !CHECKS.contains(&a.as_str())) {
        return false;
    }
    let Some(ty) = type_child(param) else { return false };
    let (element, array) = if ty.kind() == ARRAY_TYPE {
        (ty.first_child().and_then(simple_type), true)
    } else {
        (simple_type(ty), false)
    };
    let Some(element) = element else { return false };
    match handler {
        Handler::Spring => element == "String",
        Handler::JaxRs if array => element == "byte",
        Handler::JaxRs => matches!(element.as_str(), "String" | "InputStream" | "Reader"),
    }
}

fn text(token: SyntaxToken<'_>) -> String {
    String::from_utf8_lossy(token.text()).into_owned()
}

/// The declared variables of a file with a type: locals in text order, and the fields of
/// each class.
struct FileVars {
    /// Start and end of the declaration, name, type.
    locals: Vec<(u32, u32, String, String)>,
    fields: HashMap<NodeId, Rc<HashMap<String, String>>>,
}

impl FileVars {
    fn new(scopes: &Scopes<'_>) -> Self {
        let mut locals = Vec::new();
        let mut fields: HashMap<NodeId, HashMap<String, String>> = HashMap::new();
        for var in scopes.variables() {
            let Some(ty) = var.ty.and_then(simple_type) else { continue };
            if var.kind == VarKind::Field {
                if let Some(owner) = var.owner {
                    fields.entry(owner.id()).or_default().insert(text(var.name), ty);
                }
            } else {
                let at = var.node.text_range();
                locals.push((at.start, at.end, text(var.name), ty));
            }
        }
        locals.sort_by_key(|l| l.0);
        Self { locals, fields: fields.into_iter().map(|(k, v)| (k, Rc::new(v))).collect() }
    }
}

/// One body: its parameters, local variables and the fields of its class.
struct JavaLang {
    params: Vec<(Option<String>, bool)>,
    locals: HashMap<String, String>,
    fields: Rc<HashMap<String, String>>,
}

impl JavaLang {
    fn new(vars: &FileVars, node: SyntaxNode<'_>, kind: BodyKind, class: Option<String>) -> Self {
        let models = models();
        let mut params = Vec::new();
        let handler = if kind == BodyKind::Method { handler(node) } else { None };
        if kind == BodyKind::Method {
            params.push((class, false));
        }
        for p in
            node.child(PARAM_LIST).into_iter().flat_map(SyntaxNode::children).filter(|c| c.kind() == PARAM)
        {
            let ty = type_child(p).and_then(simple_type);
            let closed = ty.as_deref().is_some_and(|t| CLOSED_TYPES.contains(&t));
            let typed = ty.as_deref().is_some_and(|t| models.is_input_type(t));
            let bound = annotations(p).iter().any(|a| models.is_input_annotation(a));
            let implicit = handler.is_some_and(|h| bound_without_annotation(p, h));
            params.push((ty, !closed && (typed || bound || implicit)));
        }
        let range = node.text_range();
        let first = vars.locals.partition_point(|l| l.0 < range.start);
        let mut locals = HashMap::new();
        for (_, end, name, ty) in vars.locals[first..].iter().take_while(|l| l.0 < range.end) {
            if *end <= range.end {
                locals.entry(name.clone()).or_insert_with(|| ty.clone());
            }
        }
        let fields =
            this_class(node).and_then(|owner| vars.fields.get(&owner.id()).cloned()).unwrap_or_default();
        Self { params, locals, fields }
    }
}

impl Lang for JavaLang {
    fn param(&self, index: usize) -> (Option<String>, bool) {
        self.params.get(index).cloned().unwrap_or((None, false))
    }

    fn local_type(&self, name: &str) -> Option<String> {
        self.locals.get(name).cloned()
    }

    fn field_type(&self, name: &str) -> Option<String> {
        let name = name.rsplit('.').next().unwrap_or(name);
        self.fields.get(name).cloned()
    }

    fn type_named(&self, written: &str) -> Option<String> {
        simple_written(written)
    }

    fn static_key(&self, symbol: &str) -> String {
        let parts: Vec<&str> = symbol.split('.').collect();
        if parts.len() > 2 && parts[0].starts_with(|c: char| c.is_ascii_lowercase()) && parts[0] != "super" {
            return parts[parts.len() - 2..].join(".");
        }
        symbol.to_owned()
    }

    fn target(&self, target: Target<'_>, arity: usize) -> Option<String> {
        match target {
            Target::Static(symbol) => {
                if let Some(name) = symbol.strip_prefix("super.") {
                    return Some(format!("U|{name}/{arity}"));
                }
                match symbol.rsplit_once('.') {
                    Some((ty, name)) => Some(format!("Q|{ty}|{name}/{arity}")),
                    None => Some(format!("S|{symbol}/{arity}")),
                }
            }
            Target::Virtual { ty: Some(ty), selector } => Some(format!("Q|{ty}|{selector}/{arity}")),
            Target::Virtual { ty: None, .. } => None,
        }
    }

    fn typed_targets(&self) -> bool {
        true
    }

    fn concat_sink(&self, prefix: &[u8]) -> Option<(Kinds, &'static str)> {
        let rest = prefix.strip_prefix(b"redirect:")?;
        (tx0_taint::fixed_kinds(rest) & Kinds::REDIRECT.0 == 0).then_some((Kinds::REDIRECT, "redirect:"))
    }
}

/// The key of a record: `package.Class#method/arity`, or the path of a lambda.
fn record_key(func: &tx0_ir::FuncKey, arity: usize) -> String {
    let package = if func.package.is_empty() { String::new() } else { format!("{}.", func.package) };
    let path = &*func.path;
    if path.ends_with(')')
        && let Some((head, _)) = path.split_once('(')
        && let Some((class, method)) = head.rsplit_once('.')
    {
        return format!("{package}{class}#{method}/{arity}");
    }
    format!("{package}{path}")
}

/// Adds the flow records of a file's bodies to its summary.
pub(crate) fn add_flows(cx: &Context<'_>, b: &mut Builder) {
    let tree = cx.tree();
    let scopes = Scopes::of(cx);
    let vars = FileVars::new(&scopes);
    let lowered = Lowered::of(cx);
    let models = models();
    let mut flows = Vec::new();
    let mut drafts = Vec::new();
    for item in &lowered.bodies {
        let node = tree.node(item.node);
        if node.kind() == tx0_java::kind::LAMBDA_EXPR {
            continue;
        }
        let class = this_class(node).map(crate::decl::name_text);
        let lang = JavaLang::new(&vars, node, item.body.kind, class);
        let arity = item.body.params.len() - usize::from(item.body.kind == BodyKind::Method);
        let key = record_key(&item.body.func, arity);
        if !item.body.flags.contains(tx0_ir::BodyFlags::OPAQUE) {
            drafts.push(crate::deep::draft(node, &item.body, key.clone(), &lang));
        }
        flows.push(tx0_taint::analyze(&item.body, key, models, &lang));
    }
    let symbol = |span: Span| cx.symbol(tree.token_at_offset(span.start).parent());
    tx0_taint::add_flows(b, flows, &symbol);
    let place = |span: Span| Some((span, symbol(span)));
    tx0_deep::add_records(b, drafts, &place);
}

/// How Java calls find their targets, see the [module documentation](self).
pub(crate) struct JavaResolve;

/// The type declaration of a file with the given qualified name.
fn own_type(summary: &Summary, qualified: &str) -> Option<u32> {
    (0..u32::try_from(summary.types.len()).ok()?).find(|&t| summary.qualified_name(t) == qualified)
}

impl Resolve for JavaResolve {
    fn candidates(
        &self,
        cx: &mut ProjectContext<'_>,
        from_file: u32,
        from: &str,
        target: &str,
    ) -> Vec<String> {
        let Some(class) = from.split_once('#').map(|(c, _)| c) else { return Vec::new() };
        let (target, args) = target.split_once('!').unwrap_or((target, ""));
        let args: Vec<String> = args.split(',').map(|a| written_type(a, &[])).collect();
        let summary = cx.summary_of(from_file);
        let Some(decl) = own_type(summary, class) else { return Vec::new() };
        let me = TypeId { file: from_file, decl };
        let mut types: Vec<TypeId> = Vec::new();
        let member: &str;
        if let Some(m) = target.strip_prefix("S|") {
            member = m;
            let mut at = Some(decl);
            while let Some(d) = at {
                types.push(TypeId { file: from_file, decl: d });
                at = summary.types.get(d as usize).map(|t| t.outer).filter(|&o| o != tx0_project::NONE);
            }
            types.extend(cx.ancestors(me).unwrap_or_default());
        } else if let Some(m) = target.strip_prefix("U|") {
            member = m;
            types.extend(cx.ancestors(me).unwrap_or_default());
        } else if let Some(rest) = target.strip_prefix("Q|") {
            let Some((ty, m)) = rest.split_once('|') else { return Vec::new() };
            member = m;
            let Resolved::Type(t) = cx.resolve_in(from_file, decl, ty) else { return Vec::new() };
            types.push(t);
            types.extend(cx.ancestors(t).unwrap_or_default());
            let below = cx.descendants(t);
            if below.len() > 8 {
                return Vec::new();
            }
            types.extend(below);
        } else {
            return Vec::new();
        }
        let mut out = Vec::new();
        for t in types {
            // An overload with the same number of parameters whose types cannot take the
            // arguments, as `queryOne(JdbcTemplate, String, Class)` for
            // `queryOne(sql, new Object[] {id}, mapper)`, is not the method called.
            if !accepts(cx, t, member, &args) {
                continue;
            }
            let key = format!("{}#{member}", cx.qualified(t));
            if !out.contains(&key) {
                out.push(key);
            }
        }
        out
    }
}

/// Whether the type `t` declares no method `name/arity`, or one whose parameter types may
/// take arguments of these types (an unknown type may be any).
fn accepts(cx: &mut ProjectContext<'_>, t: TypeId, member: &str, args: &[String]) -> bool {
    let Some((name, arity)) = member.rsplit_once('/') else { return true };
    let Ok(arity) = arity.parse::<usize>() else { return true };
    if args.iter().all(String::is_empty) {
        return true;
    }
    let summary = cx.summary_of(t.file);
    let Some(decl) = summary.types.get(t.decl as usize) else { return true };
    let tparams: Vec<&str> = summary.str(decl.tparams).split(',').filter(|p| !p.is_empty()).collect();
    let mut declared = false;
    for m in summary.members_of(decl) {
        if summary.str(m.name) != name || summary.params_of(m).len() != arity {
            continue;
        }
        declared = true;
        let params = summary.params_of(m);
        // The last parameter may be varargs, which the summary writes as an array: it takes
        // one value of the element type as well.
        let fits = params.iter().zip(args).enumerate().all(|(i, (&p, arg))| {
            let param = written_type(summary.str(p), &tparams);
            (i + 1 == params.len() && param.ends_with("[]")) || may_take(&param, arg)
        });
        if fits {
            return true;
        }
    }
    !declared
}

/// A type without type arguments and package, and empty for varargs and a type variable
/// (`T`, `R`, a parameter of the type), which may be any type.
fn written_type(written: &str, tparams: &[&str]) -> String {
    // Varargs take one value of the element type as well as an array: any is taken.
    if written.contains("...") {
        return String::new();
    }
    let mut out = String::new();
    let mut depth = 0u32;
    for c in written.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            _ if depth == 0 && !c.is_whitespace() => out.push(c),
            _ => {}
        }
    }
    let base = out.trim_end_matches("[]");
    let dims = &out[base.len()..];
    let base = base.rsplit('.').next().unwrap_or(base);
    let variable = tparams.contains(&base)
        || (!base.is_empty()
            && base.len() <= 2
            && base.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
    if variable { String::new() } else { format!("{base}{dims}") }
}

/// Whether a parameter of type `param` may take an argument of type `arg`, where the types
/// tell for certain: a `String` only goes to a `String` or one of its supertypes, an array
/// only to an array or `Object`, and no other class to a `String` or an array. Anything
/// else may be a subtype and is taken.
fn may_take(param: &str, arg: &str) -> bool {
    const STRING_SUPERS: &[&str] =
        &["String", "Object", "CharSequence", "Comparable", "Serializable", "Constable"];
    // The type of `new Object[] {...}` may be known only by its elements.
    if param.is_empty() || arg.is_empty() || param == arg || param.trim_end_matches("[]") == arg {
        return true;
    }
    let array = |t: &str| t.ends_with("[]");
    if array(arg) {
        return array(param) || matches!(param, "Object" | "Serializable" | "Cloneable");
    }
    if arg == "String" {
        return STRING_SUPERS.contains(&param);
    }
    if param == "String" || array(param) {
        // Only a String or an array goes there; `arg` is neither and names a class.
        return !arg.starts_with(|c: char| c.is_ascii_uppercase());
    }
    true
}
