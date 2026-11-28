use std::collections::HashMap;
use std::sync::OnceLock;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{Body, Call, Callee, Pooled};
use tx0_nullflow::{Finding, Kind, Lang, ModelTable, Source, Target, qualified, solve_file};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxTree;

use super::info;
use crate::lower::{LoweredBody, Mode, lower_file_as};
use crate::scope::Scopes;

/// `document.querySelector(".x").textContent`, `find(items, id).name` where `find` ends in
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
/// non-null assertions (`x!`) are understood.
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

pub(crate) const LANG: Lang =
    Lang { truthiness: true, receiver_deref: true, index_deref: true, assertions: &["ts.nonnull"], dunder_safe: false };

impl Rule for NullDereferenceAcrossCalls {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree: &SyntaxTree = cx.tree();
        if crate::summary::is_test(cx.path()) || cx.path().ends_with(".d.ts") {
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
        let resolve = |i: usize, call: &Call<Pooled>| targets(&by_path, &bodies[i], call);
        let name = |i: usize| bodies[i].path.clone();
        let results = solve_file(&refs, &LANG, &resolve, &name);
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

fn targets(by_path: &HashMap<String, usize>, from: &LoweredBody, call: &Call<Pooled>) -> Vec<Target> {
    let body = &from.body;
    let arity = body.list(call.args).len();
    match call.callee {
        Callee::Static(sym) => {
            let text = body.symbol(sym);
            if let Some(path) = text.strip_prefix(':') {
                return by_path.get(path).map(|&i| Target::Body(i)).into_iter().collect();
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
                    .map(|&i| Target::Body(i))
                    .into_iter()
                    .collect();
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
