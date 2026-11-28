use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::{SyntaxNode, TriviaClass};
use tx0_ts::kind::{BLOCK, ELSE_KW, IF_STMT};

use super::{info, shape};

/// `else { if (b) { ... } }` with nothing else in the block is an `else if` written with
/// an extra level of nesting. Writing `else if (b)` keeps the chain flat.
///
/// The fix replaces the block by the `if` statement inside it. It is offered only when the
/// block holds no comment, which would otherwise be lost.
pub(crate) struct LonelyIfInElse(RuleInfo);

impl LonelyIfInElse {
    pub(crate) fn new() -> Self {
        Self(info(
            "lonely-if-in-else",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an else block holds a single if statement",
        ))
    }
}

impl Default for LonelyIfInElse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LonelyIfInElse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(IF_STMT) {
            if statement.child_token(ELSE_KW).is_none() {
                continue;
            }
            let Some(block) = statement.children().nth(2).filter(|b| b.kind() == BLOCK) else { continue };
            let mut inside = block.children();
            let (Some(inner), None) = (inside.next(), inside.next()) else { continue };
            if inner.kind() != IF_STMT {
                continue;
            }
            let Some(keyword) = inner.first_token() else { continue };
            let text = cx.text_of(inner).to_owned();
            let report = cx.report_span(
                shape::span_of(keyword),
                crate::symbol(inner),
                "this `if` is the only statement of an `else` block; write `else if`",
            );
            if has_comment(block) {
                report.emit();
            } else {
                report.fix(Applicability::Safe, "write `else if`", vec![replace(block, text)]).emit();
            }
        }
    }
}

/// Whether a comment is written inside a node, after its first token.
fn has_comment(node: SyntaxNode<'_>) -> bool {
    node.tokens().skip(1).any(|t| t.leading_trivia().any(|p| p.class() == TriviaClass::Comment))
}
