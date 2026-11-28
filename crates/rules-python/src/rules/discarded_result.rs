use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, EXPR_STMT, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::callee_last;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `sorted(items)`, `map(print, names)`, `", ".join(parts)` on a line of their own: these
/// calls change nothing and only return something, and the result is dropped. `sorted`
/// returns a new list where `items.sort()` sorts in place; `map`, `filter`, `zip`,
/// and `enumerate` are lazy and do nothing until iterated; strings cannot change,
/// so their methods return new strings.
///
/// Reported are those builtins, and methods called directly on a string literal, as
/// expression statements. `encode` and `decode` on a literal are left alone, since they
/// are a way to check that a codec exists.
pub(crate) struct DiscardedResult(RuleInfo);

impl DiscardedResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "discarded-result",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of a call that has no other effect is dropped",
        ))
    }
}

impl Default for DiscardedResult {
    fn default() -> Self {
        Self::new()
    }
}

const PURE: &[&str] = &["sorted", "reversed", "map", "filter", "zip", "enumerate"];

impl Rule for DiscardedResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().map(unparen).filter(|c| c.kind() == CALL_EXPR) else {
                continue;
            };
            let Some(callee) = call.first_child() else { continue };
            if callee.kind() == ATTRIBUTE_EXPR {
                let on_literal = callee.first_child().map(unparen).is_some_and(|r| r.kind() == STRING_LIT);
                let method = String::from_utf8_lossy(callee_last(call).unwrap_or(b"")).into_owned();
                // Encoding a literal is a way to check that a codec or error handler exists.
                if !on_literal || method == "encode" || method == "decode" {
                    continue;
                }
                cx.report(
                    call,
                    format!("strings do not change, so the string `{method}` returns is lost here"),
                )
                .emit();
                continue;
            }
            let Some(last) = callee_last(call) else { continue };
            if !PURE.iter().any(|p| p.as_bytes() == last) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name) = scopes.builtin(callee) else { continue };
            let why = if name == "sorted" { "returns a new list" } else { "is lazy" };
            cx.report(call, format!("`{name}` {why}, and its result is dropped here, so this does nothing"))
                .emit();
        }
    }
}
