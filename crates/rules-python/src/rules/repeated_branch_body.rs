use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BREAK_STMT, CONTINUE_STMT, IF_STMT, PASS_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::{If, same_statements};

use super::info;

/// When two branches of a chain do exactly the same, either one of them was meant to differ or
/// the conditions can be combined with `or`. Bodies of a single simple statement such as
/// `pass`, `continue` or `return` are common and left alone, as is a chain whose branches are
/// all the same, which another rule reports.
pub(crate) struct RepeatedBranchBody(RuleInfo);

impl RepeatedBranchBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-branch-body",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "two branches of an if-elif chain have the same body, so their conditions could be joined",
        ))
    }
}

impl Default for RepeatedBranchBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedBranchBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(chain) = If::of(stmt) else { continue };
            let mut blocks: Vec<_> = chain.branches.iter().map(|(_, b)| *b).collect();
            blocks.extend(chain.otherwise);
            if blocks.len() < 3 && chain.otherwise.is_some() || blocks.len() < 2 {
                continue;
            }
            if blocks.windows(2).all(|w| same_statements(w[0], w[1])) {
                continue;
            }
            for (at, block) in blocks.iter().enumerate() {
                let statements: Vec<_> = block.children().collect();
                let trivial = match statements.as_slice() {
                    [only] => {
                        [PASS_STMT, CONTINUE_STMT, BREAK_STMT].contains(&only.kind())
                            || only.kind() == RETURN_STMT
                                && only.children().all(|c| {
                                    c.kind() == tx0_python::kind::LITERAL
                                        || c.kind() == tx0_python::kind::NAME
                                })
                    }
                    _ => false,
                };
                if trivial {
                    continue;
                }
                if blocks[..at].iter().any(|b| same_statements(*b, *block)) {
                    let first = block.children().next().unwrap_or(*block);
                    cx.report(first, "this branch does the same as an earlier one").emit();
                    break;
                }
            }
        }
    }
}
