use std::collections::HashMap;
use std::sync::OnceLock;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{Body, Call, Callee, Pooled};
use tx0_nullflow::{Finding, Kind, Lang, ModelTable, Source, Target, qualified, solve_file};
use tx0_rule::{Context, Rule};

use super::info;
use crate::lower::{Lowered, LoweredBody};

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
        .map(Target::Body)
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
