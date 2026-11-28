use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, ATTRIBUTE_EXPR, BLOCK, MODULE, NAME, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule};

use crate::syntax::{may_vary, same_tokens};

use super::info;

/// Two assignments in a row to the same `d[key]` or `obj.attr`, where the second does not read
/// the first, leave only the second value. One of the targets usually has a wrong key or name.
pub(crate) struct OverwrittenItem(RuleInfo);

impl OverwrittenItem {
    pub(crate) fn new() -> Self {
        Self(info(
            "overwritten-item",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an item or attribute is assigned and then assigned again by the next statement, so the first value is lost",
        ))
    }
}

impl Default for OverwrittenItem {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverwrittenItem {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        for block in cx.nodes_of(BLOCK).chain(cx.nodes_of(MODULE)) {
            let statements: Vec<_> = block.children().collect();
            for pair in statements.windows(2) {
                let [stmt, next] = pair else { continue };
                if stmt.kind() != ASSIGN_STMT || next.kind() != ASSIGN_STMT {
                    continue;
                }
                let parts: Vec<_> = stmt.children().collect();
                let [target, _] = parts.as_slice() else { continue };
                if target.kind() != SUBSCRIPT_EXPR && target.kind() != ATTRIBUTE_EXPR || may_vary(*target) {
                    continue;
                }
                let next_parts: Vec<_> = next.children().collect();
                let [next_target, next_value] = next_parts.as_slice() else { continue };
                if !same_tokens(*target, *next_target) {
                    continue;
                }
                let base = target.first_child().map(tx0_syntax::SyntaxNode::text).unwrap_or_default();
                let root = base.split(|b| *b == b'.' || *b == b'[').next().unwrap_or(base);
                let reads = std::iter::once(*next_value)
                    .chain(next_value.descendants())
                    .any(|n| n.kind() == NAME && n.text() == root);
                if !reads {
                    cx.report(*next_target, "this overwrites the value the previous statement just assigned")
                        .emit();
                }
            }
        }
    }
}
