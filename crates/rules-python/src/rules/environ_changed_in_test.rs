use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, CALL_EXPR, DEL_STMT, FUNCTION_DEF, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{method_call, qualified};
use crate::pytest::is_test;
use crate::scope::Scopes;

use super::info;

/// An assignment to `os.environ[...]`, or a call of its `update`, `pop` or `setdefault`, in a test
/// stays in effect after the test, and tests then pass or fail depending on their order.
/// pytest's `monkeypatch.setenv` and `unittest.mock.patch.dict` undo the change afterwards.
pub(crate) struct EnvironChangedInTest(RuleInfo);

impl EnvironChangedInTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "environ-changed-in-test",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a test changes `os.environ` directly, so the change leaks into the tests that run after it",
        ))
    }
}

impl Default for EnvironChangedInTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnvironChangedInTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::pytest::is_test_module(cx) {
            return;
        }
        if !cx.text().contains("environ") || !cx.text().contains("def test") {
            return;
        }
        let mut scopes = None;
        for node in cx.nodes_of(SUBSCRIPT_EXPR).chain(cx.nodes_of(CALL_EXPR)) {
            let base = if node.kind() == SUBSCRIPT_EXPR {
                let written = node.parent().is_some_and(|p| {
                    (p.kind() == ASSIGN_STMT && p.children().last() != Some(node)) || p.kind() == DEL_STMT
                });
                if !written {
                    continue;
                }
                node.first_child()
            } else {
                match method_call(node) {
                    Some((receiver, b"update" | b"pop" | b"setdefault" | b"clear")) => Some(receiver),
                    _ => continue,
                }
            };
            let Some(base) = base.filter(|b| b.text().ends_with(b"environ")) else { continue };
            if !node.ancestors().find(|a| a.kind() == FUNCTION_DEF).is_some_and(is_test) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if qualified(scopes, base).as_deref() == Some("os.environ") {
                cx.report(
                    node,
                    "this change to `os.environ` outlives the test; `monkeypatch.setenv` undoes it",
                )
                .emit();
            }
        }
    }
}
