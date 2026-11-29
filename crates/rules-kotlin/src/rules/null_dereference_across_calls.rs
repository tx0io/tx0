use std::collections::HashMap;
use std::sync::OnceLock;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{Body, Call, Callee, Pooled};
use tx0_nullflow::{
    CallInfo, Finding, Kind, Lang, ModelTable, Nullness, Source, Target, qualified, solve_file,
};
use tx0_rule::{Context, Rule};

use super::info;
use crate::lower::{Declared, Lowered, LoweredBody};

/// `System.getProperty("app.home").trim()`, `reader.readLine().length`: a Java method
/// returns `null` when it finds nothing, and Kotlin, which sees its result as a platform
/// type, lets the caller use it without a check, which throws `NullPointerException`.
///
/// Calls go to Java methods of the JDK and of the servlet API that return `null`, in the
/// table `models/null.txt`, and to functions of the same file, whose results count as
/// null only where they write `null` or return such a call's result. Also reported:
/// passing `null`, or such a result, to a parameter that the callee dereferences on every
/// path before any test. Safe calls, `?:`, `!!`, `is` checks, `when`, `requireNotNull`,
/// `isNullOrEmpty` and locals declared with a type that is not nullable (which Kotlin
/// checks where they are assigned) are understood.
///
/// Functions of the file with a declared return type are left to the compiler, which
/// makes callers test a `T?` result, and so are their parameters. `System.getProperty`
/// with a property that the JVM always defines, such as `os.name`, is not null.
pub(crate) struct NullDereferenceAcrossCalls(RuleInfo);

impl NullDereferenceAcrossCalls {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-dereference-across-calls",
            Tier::All,
            Level::Warning,
            &["bug", "deep"],
            "the result of a call that can return `null`, often a Java method, is used without a check",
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
            .unwrap_or_else(|e| panic!("Kotlin null model: {e}"))
    })
}

pub(crate) const LANG: Lang = Lang {
    truthiness: false,
    receiver_deref: true,
    index_deref: true,
    assertions: &["kt.nonnull"],
    awaits: &[],
    null_safe: &[],
    dunder_safe: false,
};

impl Rule for NullDereferenceAcrossCalls {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path().to_ascii_lowercase();
        if path.contains("/test/") || path.contains("test.kt") || path.contains("/commontest/") {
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
                // The compiler checks what is passed to a function of the file.
                if let Kind::NullArgument { callee, .. } = &finding.kind
                    && by_path.contains_key(callee.as_str())
                {
                    continue;
                }
                if !servlet_request(tree, finding) {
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
                Source::Model => format!(
                    "`{callee}` is a Java method that returns `null` when it finds nothing; Kotlin does not check its platform type"
                ),
                Source::Project => format!("`{callee}` returns `null` on some path"),
            };
            (
                format!("`{callee}(...)` can return `null`, and its result is used here without a check"),
                format!("{why}; use `?.`, `?:` or declare the type as nullable"),
            )
        }
        Kind::NullArgument { callee, param, from_call, .. } => {
            let what = match from_call {
                Some(c) => format!("the result of `{c}(...)`, which can be `null`,"),
                None => "`null`".to_owned(),
            };
            (
                format!(
                    "{what} is passed to `{callee}`, which uses its argument {} without a check",
                    param + 1
                ),
                format!("`{callee}` uses that parameter on every path before testing it"),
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
) -> Vec<Target> {
    by_path
        .get(path)
        .into_iter()
        .flatten()
        .copied()
        .filter(|&i| bodies[i].signature.params.len() == arity)
        .map(|i| match bodies[i].signature.ret {
            // An inferred type may be a platform type, which callers can use unchecked.
            Declared::Unknown => Target::Body(i),
            // The compiler makes callers test a nullable result.
            Declared::Nullable => {
                Target::Known(CallInfo { name: bodies[i].path.clone(), ..CallInfo::default() })
            }
            Declared::NonNull => Target::Known(CallInfo {
                ret: Nullness::NonNull,
                name: bodies[i].path.clone(),
                ..CallInfo::default()
            }),
        })
        .collect()
}

/// System properties that every JVM defines.
const ALWAYS_DEFINED: &[&str] = &[
    "file.separator",
    "java.class.path",
    "java.home",
    "java.io.tmpdir",
    "java.vendor",
    "java.version",
    "line.separator",
    "os.arch",
    "os.name",
    "os.version",
    "path.separator",
    "user.dir",
    "user.home",
    "user.name",
];

/// `System.getProperty("os.name")`.
fn always_defined(body: &Body, call: &Call<Pooled>, selector: &str) -> bool {
    matches!(selector, "System.getProperty" | "java.lang.System.getProperty")
        && body.list(call.args).len() == 1
        && body.list(call.args).first().and_then(|&a| body.constant(a)).is_some_and(|c| {
            matches!(c, tx0_ir::Constant::Str(s) if ALWAYS_DEFINED.iter().any(|p| p.as_bytes() == &s[..]))
        })
}

fn targets(
    by_path: &HashMap<&str, Vec<usize>>,
    bodies: &[LoweredBody],
    from: &LoweredBody,
    call: &Call<Pooled>,
) -> Vec<Target> {
    let body = &from.body;
    let arity = body.list(call.args).len();
    match call.callee {
        Callee::Static(sym) => {
            let text = body.symbol(sym);
            if let Some(path) = text.strip_prefix(':') {
                return same_file(by_path, bodies, path, arity);
            }
            if text.ends_with(".<init>") || text.starts_with("kotlin.") {
                return Vec::new();
            }
            let found = same_file(by_path, bodies, text, arity);
            if !found.is_empty() {
                return found;
            }
            if always_defined(body, call, text) {
                return Vec::new();
            }
            model(text, arity)
        }
        Callee::Virtual { receiver, selector } => {
            let sel = body.symbol(selector);
            if let Some(class) = &from.class
                && body.params.first().is_some_and(|p| p.kind == tx0_ir::ParamKind::Receiver)
                && body.params_of(tx0_ir::BlockId::ENTRY).first() == Some(&receiver)
            {
                return same_file(by_path, bodies, &format!("{class}.{sel}"), arity);
            }
            match qualified(body, receiver) {
                Some(q) if always_defined(body, call, &format!("{q}.{sel}")) => Vec::new(),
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

fn model(selector: &str, arity: usize) -> Vec<Target> {
    models().call(selector, arity, false).map(Target::Known).into_iter().collect()
}

/// Methods of the servlet API's requests that return `null` when the request lacks what
/// they look for. Other libraries have methods of the same names that do not, such as a
/// `getHeader` that returns an array.
const SERVLET: &[&str] = &["getParameter", "getHeader", "getQueryString", "getCookies"];

/// Whether a finding stands: one on a method of [`SERVLET`] only where its receiver is a
/// parameter or property declared with a type named as a request, such as
/// `HttpServletRequest`.
fn servlet_request(tree: &tx0_syntax::SyntaxTree, finding: &Finding) -> bool {
    use tx0_kotlin::kind::{CALL_EXPR, NAME_REF, PARAM, PROPERTY_DECL};
    let Kind::ResultDeref { callee, source: Source::Model } = &finding.kind else { return true };
    if !callee.rsplit('.').next().is_some_and(|m| SERVLET.contains(&m)) {
        return true;
    }
    let Some(span) = finding.call_span else { return false };
    let Some(call) = tree
        .token_at_offset(span.start)
        .parent()
        .ancestors()
        .filter(|n| n.kind() == CALL_EXPR && n.text_range().start == span.start)
        .find(|n| n.text_range().end == span.end)
        .and_then(crate::syntax::Call::of)
    else {
        return false;
    };
    let Some(receiver) = call.receiver().filter(|r| r.kind() == NAME_REF) else { return false };
    let name = receiver.text();
    for scope in call.node.ancestors() {
        let decls = scope.children().chain(scope.children().flat_map(tx0_syntax::SyntaxNode::children));
        for d in decls.filter(|d| d.kind() == PARAM || d.kind() == PROPERTY_DECL) {
            if crate::syntax::name_of(d).is_some_and(|n| n.as_bytes() == name) {
                return crate::syntax::declared_type(d)
                    .is_some_and(|t| crate::syntax::text(t).trim_end_matches('?').ends_with("Request"));
            }
        }
    }
    false
}
