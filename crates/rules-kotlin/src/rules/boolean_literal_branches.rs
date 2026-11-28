use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `if (ready) true else false` is `ready`, and `if (ready) false else true` is `!ready`. The
/// condition is already the Boolean wanted.
pub(crate) struct BooleanLiteralBranches(RuleInfo);

impl BooleanLiteralBranches {
    pub(crate) fn new() -> Self {
        Self(info(
            "if-yields-boolean-literals",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "an `if` gives `true` in one branch and `false` in the other",
        ))
    }
}

impl Default for BooleanLiteralBranches {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanLiteralBranches {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_EXPR) {
            let Some(condition) = if_condition(node) else { continue };
            let (Some(then), Some(otherwise)) = if_branches(node) else { continue };
            let (Some(a), Some(b)) = (boolean(then), boolean(otherwise)) else { continue };
            if a == b {
                continue;
            }
            let condition_text = text(condition).to_owned();
            let replacement = if a { condition_text } else { format!("!({condition_text})") };
            let message = if a {
                "the `if` gives its condition"
            } else {
                "the `if` gives the negation of its condition"
            };
            cx.report(node, message)
                .fix(Applicability::Safe, "use the condition", vec![tx0_rule::replace(node, replacement)])
                .emit();
        }
    }
}

/// The Boolean literal a branch gives: the literal itself, or a block that holds only it.
fn boolean(branch: SyntaxNode<'_>) -> Option<bool> {
    let value = if branch.kind() == BLOCK {
        match statements(branch).as_slice() {
            [only] => *only,
            _ => return None,
        }
    } else {
        branch
    };
    let token = unparen(value).first_token()?;
    if unparen(value).kind() != LITERAL {
        return None;
    }
    match token.kind() {
        TRUE_KW => Some(true),
        FALSE_KW => Some(false),
        _ => None,
    }
}
