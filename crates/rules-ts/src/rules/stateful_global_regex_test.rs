use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME, NAME_REF};

use super::info;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{callee, member, unparen};

/// A regular expression with the `g` or `y` flag remembers in `lastIndex` where its last
/// match ended, and `test` and `exec` start the next search from there. Shared between
/// calls, as a constant, the same expression gives `true` and then `false` for the same
/// string.
///
/// Reported are `test` calls on a `const` initialized with a regular expression literal
/// with the `g` or `y` flag, declared at the top level of the file or of another function
/// than the call. Loops that call `exec` until it returns `null` use `lastIndex` on purpose
/// and are left alone.
pub(crate) struct StatefulGlobalRegexTest(RuleInfo);

impl StatefulGlobalRegexTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "stateful-global-regex-test",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a shared regular expression with the `g` or `y` flag is used with `test` or `exec`, which resume where the last match ended",
        ))
    }
}

impl Default for StatefulGlobalRegexTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StatefulGlobalRegexTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".test(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, "test")) = callee(call).and_then(member) else { continue };
            let object = unparen(object);
            if object.kind() != NAME_REF {
                continue;
            }
            let Target::Variable(var) = scopes.resolve(object) else { continue };
            let shared = scopes.bindings(var).any(|b| {
                b.kind == BindingKind::Const
                    && b.node.first_child().is_some_and(|n| n.kind() == NAME)
                    && b.node
                        .children()
                        .last()
                        .and_then(|v| crate::regex::literal(unparen(v)))
                        .is_some_and(|l| l.flags.contains('g') || l.flags.contains('y'))
                    && crate::syntax::enclosing_function(b.node) != crate::syntax::enclosing_function(call)
            });
            if shared {
                cx.report(call, "this regular expression keeps `lastIndex` between calls, so results depend on the previous one").emit();
            }
        }
    }
}
