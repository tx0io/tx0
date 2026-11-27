use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::GLOBAL_STMT;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::enclosing_function;

/// `global $db;` in a function: the function depends on state that any code can change,
/// which hides what it needs and makes it hard to test. Passing the value in says it.
pub(crate) struct GlobalStatement(RuleInfo);

impl GlobalStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "global-statement",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a function reaches global variables with `global`",
        ))
    }
}

impl Rule for GlobalStatement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(GLOBAL_STMT).filter(|s| enclosing_function(*s).is_some()).collect();
        for node in found {
            cx.report(node, "this function uses global variables")
                .note("pass the values in as parameters")
                .emit();
        }
    }
}
