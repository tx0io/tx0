use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ELSE_CLAUSE, ELSEIF_CLAUSE, EMPTY_STMT, FOREACH_STMT, IF_STMT, SEMICOLON};
use tx0_rule::{Context, Rule};

use super::info;

/// `if ($ready); { start(); }`: a semicolon right after the condition is the whole body,
/// so the block after it runs whatever the condition says. Loops with a semicolon body
/// are a known idiom when the work happens in the header, and only `foreach`, which has
/// no such work, is reported among them.
pub(crate) struct StraySemicolonBody(RuleInfo);

impl StraySemicolonBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "stray-semicolon-body",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an if, elseif, else or foreach has an empty statement as its body",
        ))
    }
}

impl Rule for StraySemicolonBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(EMPTY_STMT) {
            if stmt.first_token().is_none_or(|t| t.kind() != SEMICOLON) {
                continue;
            }
            let Some(parent) = stmt.parent() else { continue };
            let what = match parent.kind() {
                IF_STMT if parent.children().nth(1) == Some(stmt) => "`if`",
                ELSEIF_CLAUSE if parent.children().nth(1) == Some(stmt) => "`elseif`",
                ELSE_CLAUSE => "`else`",
                FOREACH_STMT if parent.children().last() == Some(stmt) => "`foreach`",
                _ => continue,
            };
            cx.report(stmt, format!("the body of this {what} is an empty statement"))
                .note("the semicolon ends the statement; what follows runs unconditionally")
                .emit();
        }
    }
}
