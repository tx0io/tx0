use std::collections::HashMap;
use std::sync::OnceLock;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{Body, BodyKind, Call, Callee, Pooled};
use tx0_nullflow::{
    CallInfo, Finding, Kind, Lang, ModelTable, Nullness, Source, Target, qualified, solve_file,
};
use tx0_rule::{Context, Rule};

use super::info;
use crate::lower::{Lowered, LoweredBody};

/// `FindUser(id).Name` where `FindUser` returns `null` on some path,
/// `Environment.GetEnvironmentVariable("HOME").Trim()`: a method returns `null`, and its
/// caller dereferences the result without a test, which throws `NullReferenceException`.
///
/// Calls go to methods of the same file, by name and number of arguments (instance
/// methods called through `this` or without a receiver, static methods by their type),
/// and to methods of the base class library that return `null` when they find nothing,
/// in the table `models/null.txt`. A method counts as returning `null` only where it
/// writes `null` or returns the result of such a call; a result that is `null` only when
/// an argument is does not count. What an `async` method returns applies where its call
/// is awaited. Also reported: passing `null`, or such a result, to a parameter that the
/// callee dereferences on every path before any test. Conditional access, `??`, patterns,
/// `string.IsNullOrEmpty`, `ArgumentNullException.ThrowIfNull` and the null-forgiving
/// operator `!` are understood. Findings inside a `try` with a handler for the call are
/// left out. Calls of a method with overloads are not followed, because the overload is
/// not known; `HasValue`, `GetValueOrDefault` and extension methods that accept null,
/// such as `AsSpan` and `IsNullOrEmpty`, are no dereference.
pub(crate) struct NullDereferenceAcrossCalls(RuleInfo);

impl NullDereferenceAcrossCalls {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-dereference-across-calls",
            Tier::All,
            Level::Warning,
            &["bug", "deep"],
            "the result of a call that can return `null` is dereferenced without a check",
        ))
    }
}

impl Default for NullDereferenceAcrossCalls {
    fn default() -> Self {
        Self::new()
    }
}

fn models() -> &'static ModelTable {
    static MODELS: OnceLock<ModelTable> = OnceLock::new();
    MODELS.get_or_init(|| {
        ModelTable::parse(&[include_str!("../../models/null.txt")])
            .unwrap_or_else(|e| panic!("C# null model: {e}"))
    })
}

pub(crate) const LANG: Lang = Lang {
    truthiness: false,
    receiver_deref: true,
    index_deref: true,
    assertions: &["cs.nonnull"],
    awaits: &[],
    null_safe: &[
        "HasValue",
        "GetValueOrDefault",
        "AsSpan",
        "AsMemory",
        "IsNullOrEmpty",
        "IsNullOrWhiteSpace",
    ],
    dunder_safe: false,
};

impl Rule for NullDereferenceAcrossCalls {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let lower = cx.path().to_ascii_lowercase();
        if lower.contains("test") {
            return;
        }
        let lowered = Lowered::of(cx);
        let bodies = &lowered.bodies;
        if bodies.is_empty() {
            return;
        }
        let mut by_path: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, b) in bodies.iter().enumerate() {
            by_path.entry(b.path.as_str()).or_default().push(i);
        }
        let refs: Vec<&Body> = bodies.iter().map(|b| &b.body).collect();
        let resolve = |i: usize, call: &Call<Pooled>| targets(&by_path, bodies, &bodies[i], call);
        let name = |i: usize| bodies[i].path.clone();
        let results = solve_file(&refs, &LANG, &resolve, &name);
        let tree = cx.tree();
        for analysis in &results {
            for finding in &analysis.findings {
                if of_value_type(tree, finding) || not_reflection(tree, finding) {
                    continue;
                }
                let (message, note) = message(finding);
                let symbol = cx.symbol(tree.token_at_offset(finding.span.start).parent());
                cx.report_span(Span::new(finding.span.start, finding.span.end), symbol, message)
                    .note(note)
                    .emit();
            }
        }
    }
}

fn message(finding: &Finding) -> (String, String) {
    match &finding.kind {
        Kind::ResultDeref { callee, source } => {
            let why = match source {
                Source::Model => format!("`{callee}` returns `null` when it finds nothing"),
                Source::Project => format!("`{callee}` returns `null` on some path"),
            };
            (
                format!(
                    "`{callee}(...)` can return `null`, and its result is dereferenced here without a check"
                ),
                format!("{why}; test the result, or use `?.`"),
            )
        }
        Kind::NullArgument { callee, param, from_call, .. } => {
            let what = match from_call {
                Some(c) => format!("the result of `{c}(...)`, which can be `null`,"),
                None => "`null`".to_owned(),
            };
            (
                format!(
                    "{what} is passed to `{callee}`, which dereferences its argument {} without a check",
                    param + 1
                ),
                format!("`{callee}` dereferences that parameter on every path before testing it"),
            )
        }
    }
}

/// The bodies of the file a call may go to: same path, same number of parameters.
fn same_file(
    by_path: &HashMap<&str, Vec<usize>>,
    bodies: &[LoweredBody],
    path: &str,
    arity: usize,
) -> Vec<usize> {
    by_path
        .get(path)
        .into_iter()
        .flatten()
        .copied()
        .filter(|&i| bodies[i].signature.params.len() == arity && !bodies[i].overloaded)
        .collect()
}

fn targets(
    by_path: &HashMap<&str, Vec<usize>>,
    bodies: &[LoweredBody],
    from: &LoweredBody,
    call: &Call<Pooled>,
) -> Vec<Target> {
    let body = &from.body;
    let arity = body.list(call.args).len();
    let awaited = from.awaited.contains(&call.site);
    let local = |indices: Vec<usize>| -> Vec<Target> {
        indices
            .into_iter()
            .map(|i| {
                // What an async method returns is the result of awaiting its call.
                if bodies[i].body.kind == BodyKind::Async && !awaited {
                    Target::Known(CallInfo {
                        ret: Nullness::NonNull,
                        name: bodies[i].path.clone(),
                        ..CallInfo::default()
                    })
                } else {
                    Target::Body(i)
                }
            })
            .collect()
    };
    match call.callee {
        Callee::Static(sym) => {
            let text = body.symbol(sym);
            if let Some(path) = text.strip_prefix(':') {
                return local(same_file(by_path, bodies, path, arity));
            }
            if text.ends_with(".<init>") {
                return model(text, arity);
            }
            if span_overload(body, call, text) {
                return Vec::new();
            }
            let found = same_file(by_path, bodies, text, arity);
            if !found.is_empty() {
                return local(found);
            }
            model(text, arity)
        }
        Callee::Virtual { receiver, selector } => {
            let sel = body.symbol(selector);
            if let Some(class) = &from.class
                && body.params.first().is_some_and(|p| p.kind == tx0_ir::ParamKind::Receiver)
                && body.params_of(tx0_ir::BlockId::ENTRY).first() == Some(&receiver)
            {
                return local(same_file(by_path, bodies, &format!("{class}.{sel}"), arity));
            }
            match qualified(body, receiver) {
                Some(q) => {
                    let exact = model(&format!("{q}.{sel}"), arity);
                    if exact.is_empty() { model(&format!("*.{sel}"), arity) } else { exact }
                }
                None => model(&format!("*.{sel}"), arity),
            }
        }
        Callee::Value(_) | Callee::Unknown(_) => Vec::new(),
    }
}

/// `Path.GetDirectoryName(path.AsSpan())`: the overload for spans returns a span.
fn span_overload(body: &Body, call: &Call<Pooled>, selector: &str) -> bool {
    matches!(selector, "Path.GetDirectoryName" | "System.IO.Path.GetDirectoryName")
        && body.list(call.args).first().is_some_and(|&a| {
            let inner = match body.value(a).def {
                tx0_ir::Def::Inst { .. } => match body.def_inst(a) {
                    Some(tx0_ir::Inst::Call(inner)) => inner,
                    _ => return false,
                },
                tx0_ir::Def::CallResult { block, .. } => match &body.block(block).term {
                    tx0_ir::Terminator::Call { call, .. } => call,
                    _ => return false,
                },
                tx0_ir::Def::Param { .. } => return false,
            };
            matches!(inner.callee, Callee::Virtual { selector, .. }
                if matches!(body.symbol(selector), "AsSpan" | "AsMemory"))
        })
}

fn model(selector: &str, arity: usize) -> Vec<Target> {
    models().call(selector, arity, false).map(Target::Known).into_iter().collect()
}

/// Structs of the base class library and common packages, whose `default` is not null.
const STRUCTS: &[&str] = &[
    "bool",
    "byte",
    "sbyte",
    "char",
    "decimal",
    "double",
    "float",
    "int",
    "uint",
    "long",
    "ulong",
    "short",
    "ushort",
    "nint",
    "nuint",
    "Guid",
    "DateTime",
    "DateTimeOffset",
    "DateOnly",
    "TimeOnly",
    "TimeSpan",
    "KeyValuePair",
    "StringValues",
    "StringSegment",
    "Memory",
    "ReadOnlyMemory",
    "Span",
    "ReadOnlySpan",
    "CancellationToken",
    "ValueTask",
    "ValueTuple",
    "Index",
    "Range",
    "JsonElement",
    "JsonProperty",
    "SyntaxTrivia",
    "SyntaxToken",
    "SyntaxNodeOrToken",
    "TypedConstant",
    "ImmutableArray",
    "Color",
    "Point",
    "Size",
    "Rect",
    "Vector2",
    "Vector3",
    "Thickness",
    "PixelPoint",
    "PixelSize",
];

/// Whether a type, as written, is a struct whose `default` is not null: a built-in value
/// type, a tuple, a struct of [`STRUCTS`], or a struct or enum declared in the file.
fn is_struct(ty: &str, declared: &dyn Fn(&str) -> bool) -> bool {
    let ty = ty.trim();
    if ty.ends_with('?') {
        return false;
    }
    if ty.starts_with('(') {
        return true;
    }
    let base = ty.split('<').next().unwrap_or(ty).trim();
    let base = base.rsplit('.').next().unwrap_or(base);
    STRUCTS.contains(&base) || declared(base)
}

/// The element type of a collection type as written: `T` of `List<T>`, `KeyValuePair` of
/// a dictionary, `T` of `T[]`.
fn element_type(ty: &str) -> Option<&str> {
    let ty = ty.trim();
    if let Some(elem) = ty.strip_suffix("[]") {
        return Some(elem);
    }
    let base = ty.split('<').next().unwrap_or(ty).trim();
    let base = base.rsplit('.').next().unwrap_or(base);
    if base.ends_with("Dictionary") || base == "SortedList" {
        return Some("KeyValuePair");
    }
    let open = ty.find('<')?;
    let inner = ty.get(open + 1..ty.rfind('>')?)?;
    let mut depth = 0i32;
    let mut last = 0;
    for (i, c) in inner.char_indices() {
        match c {
            '<' | '(' => depth += 1,
            '>' | ')' => depth -= 1,
            ',' if depth == 0 => last = i + 1,
            _ => {}
        }
    }
    Some(inner[last..].trim())
}

/// The type written in the declaration of `name` that is visible at `node`: a parameter
/// or local of an enclosing member, or a field or property of an enclosing type.
fn declared_type(node: tx0_syntax::SyntaxNode<'_>, name: &[u8]) -> Option<String> {
    use tx0_csharp::kind::{FIELD_DECL, LOCAL_DECL, NAME, PARAM, PROPERTY_DECL, VAR_DECLARATOR};
    for scope in node.ancestors() {
        for d in scope.children().chain(
            scope.children().flat_map(tx0_syntax::SyntaxNode::children).filter(|d| d.kind() == LOCAL_DECL),
        ) {
            let k = d.kind();
            let names = if k == PARAM || k == PROPERTY_DECL {
                d.child(NAME).into_iter().collect::<Vec<_>>()
            } else if k == LOCAL_DECL || k == FIELD_DECL {
                d.children().filter(|v| v.kind() == VAR_DECLARATOR).filter_map(|v| v.child(NAME)).collect()
            } else if k == tx0_csharp::kind::PARAM_LIST {
                for p in d.children().filter(|p| p.kind() == PARAM) {
                    if p.child(NAME).is_some_and(|n| n.text() == name) {
                        return crate::lower::type_node(p)
                            .map(|t| String::from_utf8_lossy(t.text()).into_owned());
                    }
                }
                continue;
            } else {
                continue;
            };
            if names.iter().any(|n| n.text() == name) {
                let ty = crate::lower::type_node(d)?;
                if ty.text() == b"var" {
                    return None;
                }
                return Some(String::from_utf8_lossy(ty.text()).into_owned());
            }
        }
    }
    None
}

/// Whether a finding is about the `default` of a struct: the result of `FirstOrDefault`
/// and its kind on a collection of structs, or on a collection whose element type the
/// file does not say, which is left out because it is as often a struct as not.
fn of_value_type(tree: &tx0_syntax::SyntaxTree, finding: &Finding) -> bool {
    use tx0_csharp::kind::{
        ENUM_DECL, INVOCATION_EXPR, MEMBER_ACCESS, NAME, NAME_REF, RECORD_DECL, STRUCT_DECL, STRUCT_KW,
    };
    let Kind::ResultDeref { callee, source: Source::Model } = &finding.kind else { return false };
    if !callee.ends_with("OrDefault") {
        return false;
    }
    let Some(call) = finding.call_span else { return false };
    let Some(invocation) = tree
        .token_at_offset(call.start)
        .parent()
        .ancestors()
        .find(|n| n.kind() == INVOCATION_EXPR && n.text_range().start == call.start)
    else {
        return true;
    };
    let declared_structs: Vec<Vec<u8>> = tree
        .root()
        .descendants()
        .filter(|n| {
            n.kind() == STRUCT_DECL
                || n.kind() == ENUM_DECL
                || (n.kind() == RECORD_DECL && n.child_token(STRUCT_KW).is_some())
        })
        .filter_map(|n| n.child(NAME).map(|n| n.text().to_vec()))
        .collect();
    let declared = |t: &str| declared_structs.iter().any(|s| s == t.as_bytes());
    // The receiver, through `Where`, `OrderBy` and the like, down to a name.
    let mut receiver = invocation
        .first_child()
        .filter(|m| m.kind() == MEMBER_ACCESS)
        .and_then(tx0_syntax::SyntaxNode::first_child);
    while let Some(r) = receiver {
        if r.kind() == INVOCATION_EXPR {
            receiver = r
                .first_child()
                .filter(|m| m.kind() == MEMBER_ACCESS)
                .and_then(tx0_syntax::SyntaxNode::first_child);
            continue;
        }
        break;
    }
    let Some(r) = receiver else { return true };
    let name = if r.kind() == NAME_REF {
        r.first_token().map(|t| t.text().to_vec())
    } else if r.kind() == MEMBER_ACCESS {
        r.last_token().map(|t| t.text().to_vec())
    } else {
        None
    };
    let Some(ty) = name.and_then(|n| declared_type(invocation, &n)) else { return true };
    match element_type(&ty) {
        Some(elem) => is_struct(elem, &declared),
        None => true,
    }
}

/// Whether a finding is about a `GetMethod`, `GetField` or `GetProperty` that is not the
/// reflection of the base class library, which always takes a name: one without
/// arguments, or one that takes a predicate, as the type systems of compilers have.
fn not_reflection(tree: &tx0_syntax::SyntaxTree, finding: &Finding) -> bool {
    use tx0_csharp::kind::{ARG, ARG_LIST, INVOCATION_EXPR, LAMBDA_EXPR};
    let Kind::ResultDeref { callee, source: Source::Model } = &finding.kind else { return false };
    if !matches!(callee.rsplit('.').next(), Some("GetMethod" | "GetField" | "GetProperty")) {
        return false;
    }
    let Some(call) = finding.call_span else { return false };
    let Some(invocation) = tree.token_at_offset(call.start).parent().ancestors().find(|n| {
        n.kind() == INVOCATION_EXPR && n.text_range().start == call.start && n.text_range().end == call.end
    }) else {
        return false;
    };
    let Some(args) = invocation.child(ARG_LIST) else { return false };
    let mut args = args.children().filter(|a| a.kind() == ARG);
    match args.next() {
        None => true,
        Some(first) => first.descendants().any(|d| d.kind() == LAMBDA_EXPR),
    }
}
