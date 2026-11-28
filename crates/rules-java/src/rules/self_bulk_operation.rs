use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{FIELD_ACCESS, NAME_REF, THIS_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{asserted, calls_named, one_line, same_tokens, unparen};

/// `items.addAll(items)`, `items.removeAll(items)`, `items.retainAll(items)` and
/// `items.containsAll(items)` pass a collection to its own bulk method. Adding a list to
/// itself doubles it, or loops forever for some collections; the others clear it, keep it
/// as it is or always answer `true`, which is rarely what was meant: usually a different
/// collection was meant as the argument.
pub(crate) struct SelfBulkOperation(RuleInfo);

impl SelfBulkOperation {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-bulk-operation",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a collection is passed to its own `addAll`, `removeAll`, `retainAll` or `containsAll`",
        ))
    }
}

impl Default for SelfBulkOperation {
    fn default() -> Self {
        Self::new()
    }
}

const BULK: [&str; 4] = ["addAll", "removeAll", "retainAll", "containsAll"];

impl Rule for SelfBulkOperation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&[
            "addAll",
            "removeAll",
            "retainAll",
            "containsAll",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (expr, call) in calls_named(cx, &["addAll", "removeAll", "retainAll", "containsAll"]) {
            if call.arg_count() != 1 || !BULK.iter().any(|m| call.named(m)) {
                continue;
            }
            let (Some(receiver), Some(arg)) = (call.receiver, call.arguments().next()) else { continue };
            if !plain(receiver) || !same_tokens(unparen(receiver), unparen(arg)) || asserted(expr) {
                continue;
            }
            let text = one_line(cx, receiver);
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(expr, format!("`{text}` is passed to its own `{name}`"))
                .note("a different collection was probably meant as the argument")
                .emit();
        }
    }
}

/// Whether an expression is a name or a chain of field accesses on names or `this`.
fn plain(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == NAME_REF || k == THIS_EXPR => true,
        k if k == FIELD_ACCESS => expr.first_child().is_some_and(plain),
        _ => false,
    }
}
