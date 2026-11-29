use std::collections::HashMap;
use std::sync::OnceLock;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{Body, Call, Callee, Inst, Pooled, ValueId};
use tx0_nullflow::{Finding, Kind, Lang, ModelTable, Source, Target, qualified, solve_file};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxTree;
use tx0_ts::kind::{BLOCK, CATCH_CLAUSE, TRY_STMT};

use super::info;
use crate::lower::{LoweredBody, Mode, lower_file_as};
use crate::scope::Scopes;

/// `localStorage.getItem("k").length`, `find(items, id).name` where `find` ends in
/// `return undefined`: a function returns `null` or `undefined` on some path, and its
/// caller uses the result without a test, which throws a `TypeError` on that path.
///
/// Calls go to functions and methods of the same file (methods through `this`) and to
/// functions of the language and the DOM that return `null` or `undefined` when they find
/// nothing, in the table `models/null.txt`. A function counts as returning `null` or
/// `undefined` only where it writes one or returns the result of such a call; falling off
/// the end is not evidence, and a result that is null only when an argument is, as in
/// `if (x == null) return x`, is not either. Also reported: passing `null` or `undefined`,
/// or such a result, to a parameter that the callee uses on every path before any test.
/// Optional chaining, `??`, `&&`, `||`, conditional expressions, tests for truth and
/// non-null assertions (`x!`) are understood. Lookups of elements in the DOM
/// (`getElementById`, `querySelector`, `closest`) are not reported: they look up the
/// page's own elements, and code that uses the result directly does so on purpose.
pub(crate) struct NullDereferenceAcrossCalls(RuleInfo);

impl NullDereferenceAcrossCalls {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-dereference-across-calls",
            Tier::All,
            Level::Warning,
            &["bug", "deep"],
            "the result of a call that can return `null` or `undefined` is used without a check",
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
            .unwrap_or_else(|e| panic!("JavaScript null model: {e}"))
    })
}

pub(crate) const LANG: Lang = Lang {
    truthiness: true,
    receiver_deref: true,
    index_deref: true,
    assertions: &["ts.nonnull"],
    awaits: &["js.await"],
    null_safe: &[],
    dunder_safe: false,
};

impl Rule for NullDereferenceAcrossCalls {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree: &SyntaxTree = cx.tree();
        if cx.in_test_file() || cx.path().ends_with(".d.ts") {
            return;
        }
        let scopes = Scopes::of(cx);
        let bodies = lower_file_as(tree, &scopes, false, Mode::Values);
        if bodies.is_empty() {
            return;
        }
        let by_path: HashMap<String, usize> =
            bodies.iter().enumerate().map(|(i, b)| (b.path.clone(), i)).collect();
        let refs: Vec<&Body> = bodies.iter().map(|b| &b.body).collect();
        let resolve = |i: usize, call: &Call<Pooled>| targets(&by_path, &bodies, &bodies[i], call);
        let name = |i: usize| bodies[i].path.clone();
        let results = solve_file(&refs, &LANG, &resolve, &name);
        let guarded = guarded_spans(tree);
        for analysis in &results {
            for finding in &analysis.findings {
                if guarded.iter().any(|&(s, e)| s <= finding.span.start && finding.span.end <= e) {
                    continue;
                }
                if captured(tree, finding) || matches_always(tree, finding) {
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
                Source::Model => format!("`{callee}` returns `null` or `undefined` when it finds nothing"),
                Source::Project => format!("`{callee}` returns `null` or `undefined` on some path"),
            };
            (
                format!(
                    "`{callee}(...)` can return `null` or `undefined`, and its result is used here without a check"
                ),
                format!("{why}; test the result, or use `?.`"),
            )
        }
        Kind::NullArgument { callee, param, from_call, .. } => {
            let what = match from_call {
                Some(c) => format!("the result of `{c}(...)`, which can be `null` or `undefined`,"),
                None => "`null` or `undefined`".to_owned(),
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

/// The bodies of `try` statements with a `catch`, which catches what a dereference of
/// `null` throws.
fn guarded_spans(tree: &SyntaxTree) -> Vec<(u32, u32)> {
    tree.root()
        .descendants()
        .filter(|t| t.kind() == TRY_STMT && t.child(CATCH_CLAUSE).is_some())
        .filter_map(|t| t.child(BLOCK))
        .map(|b| (b.text_range().start, b.text_range().end))
        .collect()
}

/// Whether a value is a regular expression literal.
fn regexp(body: &Body, v: ValueId) -> bool {
    matches!(body.def_inst(v), Some(Inst::Alloc { ty: Some(t), .. }) if body.symbol(*t) == "RegExp")
}

/// A body of the file as a target: `async` functions return promises.
fn local(bodies: &[LoweredBody], i: usize) -> Target {
    if bodies[i].is_async { Target::AsyncBody(i) } else { Target::Body(i) }
}

fn targets(
    by_path: &HashMap<String, usize>,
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
                return by_path.get(path).map(|&i| local(bodies, i)).into_iter().collect();
            }
            model(text, arity)
        }
        Callee::Virtual { receiver, selector } => {
            let sel = body.symbol(selector);
            if let Some(class) = &from.class
                && body.params.first().is_some_and(|p| p.kind == tx0_ir::ParamKind::Receiver)
                && body.params_of(tx0_ir::BlockId::ENTRY).first() == Some(&receiver)
            {
                return by_path
                    .get(&format!("{class}.{sel}"))
                    .map(|&i| local(bodies, i))
                    .into_iter()
                    .collect();
            }
            if sel == "exec" && regexp(body, receiver) {
                return model("RegExp.exec", arity);
            }
            if sel == "match" && body.list(call.args).first().is_some_and(|&a| regexp(body, a)) {
                return model("String.match", arity);
            }
            match qualified(body, receiver) {
                Some(q) => model(&format!("{q}.{sel}"), arity),
                None => model(&format!("*.{sel}"), arity),
            }
        }
        Callee::Value(_) | Callee::Unknown(_) => Vec::new(),
    }
}

fn model(selector: &str, arity: usize) -> Vec<Target> {
    models().call(selector, arity, false).map(Target::Known).into_iter().collect()
}

/// Whether a finding is in a callback that uses the result of a call made outside it.
/// The callback runs later, after tests of the enclosing function that the facts of the
/// call do not see, such as an early return when a list built from the result is empty.
fn captured(tree: &SyntaxTree, finding: &Finding) -> bool {
    let Some(call) = finding.call_span else { return false };
    let inner = tree
        .token_at_offset(finding.span.start)
        .parent()
        .ancestors()
        .find(|n| crate::lower::is_function(n.kind()));
    inner.is_some_and(|f| {
        let r = f.text_range();
        call.start < r.start || call.end > r.end
    })
}

/// Whether a finding is about `exec` or `match` with a regular expression literal that
/// matches the empty string at the start, as `/^ */`, which always finds a match.
fn matches_always(tree: &SyntaxTree, finding: &Finding) -> bool {
    let Kind::ResultDeref { callee, source: Source::Model } = &finding.kind else { return false };
    if !matches!(callee.as_str(), "RegExp.exec" | "String.match") {
        return false;
    }
    let Some(call) = finding.call_span else { return false };
    let mut token = Some(tree.token_at_offset(call.start));
    while let Some(t) = token.filter(|t| t.text_range().start < call.end) {
        if t.kind() == tx0_ts::kind::REGEX {
            let text = t.text();
            let Some(end) = text.iter().rposition(|&c| c == b'/').filter(|&e| e > 0) else { return false };
            return tx0_nullflow::always_matches(&text[1..end]);
        }
        token = t.next_token();
    }
    false
}
