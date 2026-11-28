use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{
    BLOCK, DO_STMT, FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, LABELED_STMT, SWITCH_STMT, WHILE_STMT,
};

use super::info;

/// A label is only useful on a statement that `break` or `continue` can leave, which in
/// practice is a loop, a switch or a block. A label on any other statement is never jumped
/// to, and often is not meant as a label at all: `http://example.com` written as code is
/// the label `http` followed by a comment.
///
/// Labels on loops, switches and blocks are left alone.
pub(crate) struct LabelOnNonLoop(RuleInfo);

impl LabelOnNonLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "label-on-non-loop",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a label marks a statement that is not a loop, switch or block",
        ))
    }
}

impl Default for LabelOnNonLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LabelOnNonLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LABELED_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let jumpable =
            [FOR_STMT, FOR_IN_STMT, FOR_OF_STMT, WHILE_STMT, DO_STMT, SWITCH_STMT, BLOCK, LABELED_STMT];
        // Where the parser had to recover, as around Flow annotations in a JavaScript file, an
        // object literal can be read as a block of labeled statements.
        if !cx.tree().errors().is_empty() {
            return;
        }
        for labeled in cx.nodes_of(LABELED_STMT) {
            let Some(label) = labeled.first_child() else { continue };
            let Some(body) = labeled.children().nth(1) else { continue };
            if jumpable.contains(&body.kind()) {
                continue;
            }
            let message = format!(
                "the label `{}` marks a statement that `break` and `continue` cannot leave",
                String::from_utf8_lossy(label.text())
            );
            cx.report(label, message).emit();
        }
    }
}
