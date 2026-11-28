use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, CONDITIONAL_EXPR, IF_STMT, PREFIX_EXPR, WHILE_STMT};

use super::info;
use crate::syntax::{arguments, callee, member, unparen};

/// `match` and `exec` build an array of the match and its groups. Used only as a condition,
/// that array is thrown away; `regex.test(text)` returns the boolean without it.
///
/// Reported are `match` calls with a regular expression literal, and `exec` calls on one,
/// that are the condition of an `if`, `while` or `?:`, or the operand of `!`.
pub(crate) struct MatchUsedAsBoolean(RuleInfo);

impl MatchUsedAsBoolean {
    pub(crate) fn new() -> Self {
        Self(info(
            "match-used-as-boolean",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the result of `match` or `exec` is only tested for being truthy, where `test` says that directly",
        ))
    }
}

impl Default for MatchUsedAsBoolean {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MatchUsedAsBoolean {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("match(") && !cx.text().contains("exec(") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, method)) = callee(call).and_then(member) else { continue };
            let regex = match method {
                "match" => {
                    arguments(call).first().is_some_and(|a| crate::regex::literal(unparen(*a)).is_some())
                }
                "exec" => crate::regex::literal(unparen(object)).is_some(),
                _ => false,
            };
            if !regex {
                continue;
            }
            let mut node = call;
            while let Some(parent) = node.parent().filter(|p| p.kind() == tx0_ts::kind::PAREN_EXPR) {
                node = parent;
            }
            let Some(parent) = node.parent() else { continue };
            let condition = match parent.kind() {
                k if k == IF_STMT || k == WHILE_STMT || k == CONDITIONAL_EXPR => {
                    parent.first_child() == Some(node)
                }
                k if k == PREFIX_EXPR => parent.first_token().is_some_and(|t| t.text() == b"!"),
                _ => false,
            };
            if condition {
                cx.report(
                    call,
                    format!("`{method}` builds an array only to be tested; `test` returns the boolean"),
                )
                .emit();
            }
        }
    }
}
