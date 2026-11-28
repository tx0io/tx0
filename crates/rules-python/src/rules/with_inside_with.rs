use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, BLOCK, WITH_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// `with a: with b: ...` nests a level for nothing; `with a, b:` enters both in the same
/// order and exits them in reverse, exactly like the nested form.
pub(crate) struct WithInsideWith(RuleInfo);

impl WithInsideWith {
    pub(crate) fn new() -> Self {
        Self(info(
            "with-inside-with",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a `with` block holds only another `with`, and the two can be one statement",
        ))
    }
}

impl Default for WithInsideWith {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WithInsideWith {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("with") {
            return;
        }
        for stmt in cx.nodes_of(WITH_STMT) {
            let Some(block) = stmt.child(BLOCK) else { continue };
            let statements: Vec<_> = block.children().collect();
            let [inner] = statements.as_slice() else { continue };
            if inner.kind() == WITH_STMT
                && inner.child_token(ASYNC_KW).is_some() == stmt.child_token(ASYNC_KW).is_some()
            {
                cx.report(
                    stmt.children().find(|c| c.kind() == tx0_python::kind::WITH_ITEM).unwrap_or(stmt),
                    "this `with` holds only another `with`; one statement can enter both",
                )
                .emit();
            }
        }
    }
}
