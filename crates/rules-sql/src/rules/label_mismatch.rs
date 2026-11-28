use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{END_KW, LABEL, SHR, STMT_LIST};
use tx0_syntax::SyntaxToken;

use super::info;
use crate::flow::LOOPS;
use crate::syntax::{is_name_token, normalize};

/// `<<outer>> LOOP ... END LOOP inner;`: the label after `END LOOP` must be the label of the
/// loop it ends, and Oracle rejects another one.
pub(crate) struct LabelMismatch(RuleInfo);

impl LabelMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "label-mismatch",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the label after `END LOOP` differs from the label of the loop",
        ))
    }
}

impl Default for LabelMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LabelMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for label in cx.nodes_of(LABEL) {
            if label.parent().is_none_or(|p| p.kind() != STMT_LIST) || label.child_token(SHR).is_none() {
                continue;
            }
            let Some(name) = label.child_tokens().find(|t| is_name_token(*t)) else { continue };
            let Some(next) = label.next_sibling().filter(|n| LOOPS.contains(&n.kind())) else { continue };
            let Some(end) = end_label(next) else { continue };
            if normalize(end.text()) != normalize(name.text()) {
                let written = String::from_utf8_lossy(end.text()).into_owned();
                let declared = String::from_utf8_lossy(name.text()).into_owned();
                super::report_token(
                    cx,
                    end,
                    format!("`END LOOP {written}` ends the loop labeled `{declared}`"),
                )
                .emit();
            }
        }
    }
}

fn end_label(loop_node: tx0_syntax::SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    let mut tokens = loop_node.child_tokens().skip_while(|t| t.kind() != END_KW);
    tokens.next()?;
    tokens.next()?;
    tokens.next().filter(|t| is_name_token(*t))
}
