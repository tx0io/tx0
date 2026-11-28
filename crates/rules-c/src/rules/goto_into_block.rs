use tx0_c::kind::{COMPOUND_STMT, DECLARATION, EQ, GOTO_STMT, INIT_DECLARATOR, LABEL, LABELED_STMT, NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::function_of;
use crate::scope::Scopes;

/// `goto retry;` to a label inside a block that the `goto` is not in: the jump enters the
/// block past the declarations before the label, whose initializers do not run, so the
/// variables hold indeterminate values.
///
/// Only a block entered from outside that declares a variable with an initializer before
/// the label counts.
pub(crate) struct GotoIntoBlock(RuleInfo);

impl GotoIntoBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "goto-into-block",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a `goto` jumps into a block past declarations that initialize variables",
        ))
    }
}

impl Default for GotoIntoBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GotoIntoBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LABEL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for label in cx.nodes_of(LABEL) {
            let Some(stmt) = label.parent().filter(|p| p.kind() == LABELED_STMT) else { continue };
            let Some(function) = function_of(label) else { continue };
            let Some(body) = function.children().last() else { continue };
            // Blocks around the label inside the body, innermost first, that declare a
            // variable with an initializer before the label.
            let blocks: Vec<_> = stmt
                .ancestors()
                .take_while(|a| *a != body)
                .filter(|a| a.kind() == COMPOUND_STMT)
                .filter(|block| {
                    block.children().take_while(|c| c.text_range().end <= stmt.text_range().start).any(|c| {
                        c.kind() == DECLARATION
                            && c.children()
                                .any(|d| d.kind() == INIT_DECLARATOR && d.child_token(EQ).is_some())
                    })
                })
                .collect();
            if blocks.is_empty() {
                continue;
            }
            let Some(name) = label.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) else {
                continue;
            };
            for jump in function.descendants().filter(|n| n.kind() == GOTO_STMT) {
                if jump
                    .child(NAME)
                    .and_then(tx0_syntax::SyntaxNode::first_token)
                    .is_none_or(|t| t.text() != name.text())
                {
                    continue;
                }
                let Some(block) = blocks.iter().find(|b| !jump.ancestors().any(|a| a == **b)) else {
                    continue;
                };
                if !as_written(&scopes, jump) || !as_written(&scopes, *block) {
                    continue;
                }
                let text = String::from_utf8_lossy(name.text()).into_owned();
                cx.report(
                    jump,
                    format!("`goto {text}` jumps into a block past the initialization of its variables"),
                )
                .label(label, "the label is inside that block")
                .emit();
            }
        }
    }
}
