use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `Regex("...")`, `"...".toRegex()` and `Pattern.compile("...")` parse and compile the
/// pattern each time they run. With a constant pattern inside a loop that work is repeated
/// for nothing; a property or a local outside the loop compiles it once.
pub(crate) struct RegexInLoop(RuleInfo);

impl RegexInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-compiled-in-loop",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a regular expression with a constant pattern is compiled inside a loop",
        ))
    }
}

impl Default for RegexInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let constant = match call.name() {
                Some("Regex") if call.callee.kind() == NAME_REF => {
                    call.args().first().is_some_and(|a| string_value(*a).is_some())
                }
                Some("toRegex") => call.receiver().is_some_and(|r| string_value(r).is_some()),
                Some("compile") => {
                    call.receiver().is_some_and(|r| names(r, "Pattern"))
                        && call.args().first().is_some_and(|a| string_value(*a).is_some())
                }
                _ => false,
            };
            if !constant {
                continue;
            }
            let in_loop = node
                .ancestors()
                .take_while(|a| !matches!(a.kind(), FUN_DECL | CLASS_BODY | PROPERTY_ACCESSOR))
                .any(|a| {
                    matches!(a.kind(), FOR_STMT | WHILE_STMT | DO_WHILE_STMT)
                        || a.kind() == LAMBDA_EXPR
                            && call_of_lambda(a).is_some_and(|c| {
                                matches!(
                                    c.name(),
                                    Some(
                                        "forEach"
                                            | "forEachIndexed"
                                            | "map"
                                            | "filter"
                                            | "repeat"
                                            | "flatMap"
                                            | "mapNotNull"
                                            | "any"
                                            | "all"
                                            | "count"
                                    )
                                )
                            })
                });
            if !in_loop {
                continue;
            }
            cx.report(node, "the pattern is compiled again on every pass of the loop")
                .note("compile it once, outside the loop")
                .emit();
        }
    }
}
