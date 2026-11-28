use tx0_c::kind::{GOTO_STMT, NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `goto cleanup;`: a jump to a label makes the order in which code runs depend on labels
/// that can be anywhere in the function, instead of on the structure of blocks and loops.
/// Some coding standards forbid it; others allow it for cleanup on error.
pub(crate) struct GotoStatement(RuleInfo);

impl GotoStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "goto-statement",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "control jumps to a label with `goto`",
        ))
    }
}

impl Default for GotoStatement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GotoStatement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(GOTO_STMT).collect();
        for stmt in found {
            let target = stmt.child(NAME).map(|n| String::from_utf8_lossy(n.text()).into_owned());
            let message = match target {
                Some(name) => format!("control jumps to `{name}` with `goto`"),
                None => "control jumps to a computed address with `goto`".to_owned(),
            };
            cx.report(stmt, message).emit();
        }
    }
}
