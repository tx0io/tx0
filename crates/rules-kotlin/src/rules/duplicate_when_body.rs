use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// When two branches of a `when` do exactly the same, the conditions can be listed in one
/// branch separated by commas. A copy that was meant to differ is a bug. Bodies that are a
/// single literal or name, as in a mapping table, are left out.
pub(crate) struct DuplicateWhenBody(RuleInfo);

impl DuplicateWhenBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-when-branch",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "two branches of a `when` have the same body, so their conditions could be one branch",
        ))
    }
}

impl Default for DuplicateWhenBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateWhenBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for when in cx.nodes_of(WHEN_EXPR) {
            let entries: Vec<_> = when.children().filter(|c| c.kind() == WHEN_ENTRY).collect();
            if entries.len() < 2 {
                continue;
            }
            let bodies: Vec<_> = entries.iter().map(|e| e.children().last()).collect();
            for (i, body) in bodies.iter().enumerate() {
                let Some(body) = *body else { continue };
                if trivial(body) || entries[i].child(WHEN_GUARD).is_some() {
                    continue;
                }
                let earlier = bodies[..i].iter().position(|b| b.is_some_and(|b| same_tokens(b, body)));
                let Some(j) = earlier else { continue };
                if entries[j].child(WHEN_GUARD).is_some() {
                    continue;
                }
                let (here, there) = (entries[i], entries[j]);
                cx.report(here.first_child().unwrap_or(here), "this branch does the same as an earlier one")
                    .label(there.first_child().unwrap_or(there), "the same body")
                    .note("list both conditions in one branch")
                    .emit();
            }
        }
    }
}

/// A body too small to be worth merging: a literal, a name, a block with at most one such
/// statement, or a jump.
fn trivial(body: tx0_syntax::SyntaxNode<'_>) -> bool {
    let body = if body.kind() == BLOCK {
        match statements(body).as_slice() {
            [] => return true,
            [one] => *one,
            _ => return false,
        }
    } else {
        body
    };
    matches!(
        body.kind(),
        LITERAL | NAME_REF | DOT_EXPR | STRING_TEMPLATE | BREAK_EXPR | CONTINUE_EXPR | THIS_EXPR
    ) || body.kind() == RETURN_EXPR
        && body.first_child().is_none_or(|v| matches!(v.kind(), LITERAL | NAME_REF))
        || body.kind() == PREFIX_EXPR
        || body.kind() == CALL_EXPR && body.text_range().end - body.text_range().start < 24
}
