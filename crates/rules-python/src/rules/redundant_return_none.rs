use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, RETURN_STMT};
use tx0_rule::{Context, Rule};

use crate::api::{Keyword, keyword_constant};
use crate::defs::{body, own_nodes};

use super::info;

/// A function that never returns anything else gives `None` when it reaches its end; an
/// explicit `return None` as the last statement adds nothing. Functions that return values on
/// other paths keep it, as it makes the `None` case visible there.
pub(crate) struct RedundantReturnNone(RuleInfo);

impl RedundantReturnNone {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-return-none",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a function ends with `return None` although it returns no other value, so the statement repeats what falling off the end does",
        ))
    }
}

impl Default for RedundantReturnNone {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantReturnNone {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("return None") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            let statements = body(def);
            let Some(last) = statements.last().filter(|s| s.kind() == RETURN_STMT) else { continue };
            if statements.len() < 2
                || last.first_child().is_none_or(|v| keyword_constant(v) != Some(Keyword::None))
            {
                continue;
            }
            let others = own_nodes(def).any(|n| {
                n.kind() == RETURN_STMT
                    && n != *last
                    && n.first_child().is_some_and(|v| keyword_constant(v) != Some(Keyword::None))
            });
            if !others {
                cx.report(*last, "falling off the end returns `None` already").emit();
            }
        }
    }
}
