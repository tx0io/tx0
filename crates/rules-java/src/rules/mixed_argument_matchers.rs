use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LITERAL, NAME_REF};
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// Once one argument of a stubbed or verified call is a matcher such as `any()`, Mockito
/// needs every argument to be one, and throws `InvalidUseOfMatchersException` otherwise.
/// Plain values have to be wrapped in `eq(...)`.
///
/// Reported is a call inside `when`, `given` or after `verify(...)` with at least one
/// argument that is a call of a Mockito matcher and one that is a literal or a name.
pub(crate) struct MixedArgumentMatchers(RuleInfo);

impl MixedArgumentMatchers {
    pub(crate) fn new() -> Self {
        Self(info(
            "mixed-argument-matchers",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a stubbed or verified call mixes Mockito argument matchers with plain values, which Mockito rejects at run time",
        ))
    }
}

impl Default for MixedArgumentMatchers {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MixedArgumentMatchers {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.mockito") {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["when", "given", "verify"]) {
            let target = if call.named("verify") {
                node.parent().and_then(Call::of).filter(|c| c.receiver == Some(node)).map(|c| c.args)
            } else {
                call.arguments().next().map(unparen).and_then(Call::of).map(|c| c.args)
            };
            let Some(args) = target else { continue };
            let items: Vec<SyntaxNode<'_>> = args.children().map(unparen).collect();
            let matcher = items.iter().any(|a| {
                Call::of(*a).is_some_and(|c| {
                    is_matcher(c.name.text())
                        && c.receiver
                            .is_none_or(|r| r.text() == b"Mockito" || r.text() == b"ArgumentMatchers")
                })
            });
            let plain = items.iter().any(|a| a.kind() == LITERAL || a.kind() == NAME_REF);
            if matcher && plain {
                found.push(args);
            }
        }
        found.sort_by_key(|n| n.id());
        found.dedup();
        for args in found {
            cx.report(args, "matchers and plain values are mixed; Mockito rejects this").emit();
        }
    }
}

/// Whether a method name is one of Mockito's argument matchers.
fn is_matcher(name: &[u8]) -> bool {
    matches!(
        name,
        b"any"
            | b"anyInt"
            | b"anyLong"
            | b"anyString"
            | b"anyBoolean"
            | b"anyDouble"
            | b"anyFloat"
            | b"anyList"
            | b"anyMap"
            | b"anySet"
            | b"anyCollection"
            | b"anyIterable"
            | b"eq"
            | b"argThat"
            | b"isA"
            | b"isNull"
            | b"notNull"
            | b"isNotNull"
            | b"same"
            | b"startsWith"
            | b"endsWith"
            | b"contains"
            | b"matches"
            | b"refEq"
            | b"anyByte"
            | b"anyChar"
            | b"anyShort"
            | b"nullable"
    )
}
