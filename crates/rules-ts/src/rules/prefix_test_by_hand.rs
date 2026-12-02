use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR};

use super::info;
use crate::syntax::{Constant, arguments, callee, constant, member, operation, unparen};

/// `s.indexOf(p) === 0` searches the whole string to learn whether it starts with `p`, and
/// `s.slice(0, 3) === "abc"` needs the length kept in sync with the literal.
/// `s.startsWith(p)` states the test and stops at the prefix.
///
/// Reported are `indexOf(x) === 0` and `!== 0`, and comparisons of `slice(0, n)` or
/// `substring(0, n)` with a string literal of length `n`.
///
/// Not reported in a file whose `package.json` names an older Node in `engines.node`:
/// `startsWith` and `endsWith` are counted from Node 6.
pub(crate) struct PrefixTestByHand(RuleInfo);

impl PrefixTestByHand {
    pub(crate) fn new() -> Self {
        Self(info(
            "prefix-test-by-hand",
            Tier::All,
            Level::Warning,
            &["style"],
            "a string is tested for a prefix with `indexOf(...) === 0` or a slice, where `startsWith` says it directly",
        ))
    }
}

impl Default for PrefixTestByHand {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrefixTestByHand {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::api_before(cx, (6, 0)) {
            return;
        }
        if !cx.text_has("indexOf(") && !cx.text_has("slice(0") && !cx.text_has("substring(0") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| matches!(o.operator, "===" | "!==" | "==" | "!="))
            else {
                continue;
            };
            for (call, other) in [(op.left, op.right), (op.right, op.left)] {
                let call = unparen(call);
                if call.kind() != CALL_EXPR {
                    continue;
                }
                let Some((_, method)) = callee(call).and_then(member) else { continue };
                let args = arguments(call);
                let prefix = match method {
                    "indexOf" => args.len() == 1 && constant(other) == Some(Constant::Number(0.0)),
                    "slice" | "substring" => {
                        let length = match constant(other) {
                            Some(Constant::String(s)) => {
                                u32::try_from(s.chars().count()).map_or(-1.0, f64::from)
                            }
                            _ => -1.0,
                        };
                        args.len() == 2
                            && constant(args[0]) == Some(Constant::Number(0.0))
                            && constant(args[1]) == Some(Constant::Number(length))
                    }
                    _ => false,
                };
                if prefix {
                    cx.report(expr, "this tests for a prefix, which `startsWith` says directly").emit();
                    break;
                }
            }
        }
    }
}
