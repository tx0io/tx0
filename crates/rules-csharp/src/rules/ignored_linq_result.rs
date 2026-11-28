use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{EXPR_STMT, LAMBDA_EXPR, NAME_REF};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::Call;

/// `items.Where(x => x.Done);` and `orders.Select(Process);` build a lazy query and drop it:
/// nothing is filtered and the lambda never runs. Use the result, or a loop when the lambda
/// is meant for its effects.
pub(crate) struct IgnoredLinqResult(RuleInfo);

impl IgnoredLinqResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-linq-result",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the result of a LINQ query method is ignored, so the query never runs",
        ))
    }
}

impl Default for IgnoredLinqResult {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredLinqResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const METHODS: [&str; 14] = [
            "Where",
            "Select",
            "SelectMany",
            "OrderBy",
            "OrderByDescending",
            "ThenBy",
            "Skip",
            "Take",
            "Distinct",
            "Concat",
            "Reverse",
            "Cast",
            "OfType",
            "GroupBy",
        ];
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().and_then(Call::of) else { continue };
            if call.receiver.is_none() || !METHODS.iter().any(|m| call.named(m)) {
                continue;
            }
            if !query_call(&call) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(call.node, format!("the result of `{name}` is ignored, so the query never runs"))
                .emit();
        }
    }
}

/// Whether a call is a query method rather than a method of the same name that works in
/// place, such as `List<T>.Reverse()`, `XmlReader.Skip()` or a static `Select`: the
/// receiver is not a type name, and the call takes a lambda or follows another query call.
fn query_call(call: &Call<'_>) -> bool {
    let Some(receiver) = call.receiver else { return false };
    if receiver.kind() == NAME_REF && receiver.text().first().is_some_and(u8::is_ascii_uppercase) {
        return false;
    }
    let lambda = call.arguments().any(|a| a.kind() == LAMBDA_EXPR);
    let chained = Call::of(receiver).is_some_and(|inner| {
        ["Where", "Select", "SelectMany", "OrderBy", "OrderByDescending", "GroupBy", "Distinct"]
            .iter()
            .any(|m| inner.named(m))
    });
    lambda || chained
}
