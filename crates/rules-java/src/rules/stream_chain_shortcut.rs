use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BINARY_EXPR, PREFIX_EXPR};

use super::support::calls_named;
use crate::syntax::{Call, operation, unparen};

/// `filter(p).findFirst().isPresent()`, `filter(p).count() > 0` and
/// `!stream.anyMatch(p)` ask in several steps what `anyMatch(p)` and `noneMatch(p)` answer
/// directly, and stop at the first match.
///
/// Reported is `isPresent()` on `findFirst()` or `findAny()` of `filter`, a comparison of
/// `count()` of `filter` with 0, and `anyMatch` under `!`.
pub(crate) struct StreamChainShortcut(RuleInfo);

impl StreamChainShortcut {
    pub(crate) fn new() -> Self {
        Self(info(
            "stream-chain-shortcut",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a stream pipeline takes a longer way to an answer a single operation gives, such as `filter(p).findFirst().isPresent()` for `anyMatch(p)`",
        ))
    }
}

impl Default for StreamChainShortcut {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StreamChainShortcut {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["isPresent", "count", "anyMatch"]) {
            let inner = call.receiver.map(unparen).and_then(Call::of);
            if call.named("isPresent") {
                let filtered = inner
                    .filter(|c| (c.named("findFirst") || c.named("findAny")) && c.arg_count() == 0)
                    .and_then(|c| c.receiver.map(unparen).and_then(Call::of))
                    .is_some_and(|c| c.named("filter"));
                if filtered && call.arg_count() == 0 {
                    found.push((node, "`anyMatch` answers this in one step"));
                }
            } else if call.named("count") {
                let filtered = inner.is_some_and(|c| c.named("filter"));
                let compared =
                    node.parent().filter(|p| p.kind() == BINARY_EXPR).and_then(operation).is_some_and(|op| {
                        let other = if op.left == node { op.right } else { op.left };
                        matches!(op.operator, ">" | "!=" | "==" | "<")
                            && super::facts::int_value(other) == Some(0)
                    });
                if filtered && compared && call.arg_count() == 0 {
                    found.push((node, "`anyMatch` or `noneMatch` answers this without counting"));
                }
            } else if node.parent().is_some_and(|p| p.kind() == PREFIX_EXPR && crate::syntax::negates(p)) {
                found.push((node, "`noneMatch` says this without the negation"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
