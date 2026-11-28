use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CASE_CLAUSE, SWITCH_STMT};

use super::info;
use crate::syntax::{constant, may_vary, one_line, recovered, same_tokens, unparen};

/// `case 1: ... case 1:`: a `switch` compares its value with the cases in order and runs
/// the first that matches, so a case that repeats an earlier one never runs.
///
/// Constants are compared by value, as `===` compares them, so `'a'` and `"a"` are the
/// same case and `0` and `-0` too. Other expressions are the same when they are made of
/// the same tokens and cannot give a different value the second time, because they call,
/// construct, await, assign or create nothing.
pub(crate) struct DuplicateCase(RuleInfo);

impl DuplicateCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-case",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a case of a switch repeats an earlier one",
        ))
    }
}

impl Default for DuplicateCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for switch in cx.nodes_of(SWITCH_STMT) {
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            for clause in switch.children().filter(|c| c.kind() == CASE_CLAUSE) {
                let Some(test) = clause.first_child().map(unparen) else { continue };
                if let Some(first) = seen.iter().find(|s| same_case(**s, test)).filter(|_| !recovered(test)) {
                    let shown = one_line(cx, test);
                    cx.report(test, format!("the case `{shown}` repeats an earlier one, so it never runs"))
                        .label(*first, "first here")
                        .emit();
                } else {
                    seen.push(test);
                }
            }
        }
    }
}

fn same_case(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    match (constant(a), constant(b)) {
        (Some(a), Some(b)) => a == b,
        (None, None) => same_tokens(a, b) && !may_vary(a),
        _ => false,
    }
}
