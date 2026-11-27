use tx0_config::{RuleInfo, Tier};
use tx0_php::kind::*;
use tx0_rule::{Context, Rule};

use super::info_with;
use super::metrics::{functions, own_nodes};

/// The number of paths through a function: one, plus one for each `if`, `elseif`, loop,
/// `case`, `catch`, match arm, conditional expression, `??`, `&&`, `||`, `and` and `or`. A
/// function with many paths needs many tests and is hard to change safely. The maximum
/// is the parameter `max`, 15 by default.
pub(crate) struct CyclomaticComplexity(RuleInfo);

impl CyclomaticComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "cyclomatic-complexity",
            Tier::Strict,
            &["maintainability"],
            "a function has more paths through it than the configured maximum",
            &[("max", 15, "the most paths a function may have")],
        ))
    }
}

impl Rule for CyclomaticComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let mut found = Vec::new();
        for (function, name, at) in functions(cx) {
            let mut paths = 1usize;
            for node in own_nodes(function) {
                paths += match node.kind() {
                    IF_STMT | ELSEIF_CLAUSE | WHILE_STMT | DO_STMT | FOR_STMT | FOREACH_STMT
                    | CATCH_CLAUSE | CONDITIONAL_EXPR => 1,
                    CASE_CLAUSE => usize::from(node.first_token().is_some_and(|t| t.kind() == CASE_KW)),
                    MATCH_ARM => usize::from(node.first_token().is_none_or(|t| t.kind() != DEFAULT_KW)),
                    BINARY_EXPR => usize::from(
                        node.child_tokens()
                            .next()
                            .is_some_and(|t| matches!(t.kind(), AMP2 | PIPE2 | AND_KW | OR_KW | QUESTION2)),
                    ),
                    _ => 0,
                };
            }
            if i64::try_from(paths).unwrap_or(i64::MAX) > max {
                found.push((at, name, paths));
            }
        }
        for (at, name, paths) in found {
            cx.report(at, format!("{name} has {paths} paths, more than {max}"))
                .note("split it into smaller functions")
                .emit();
        }
    }
}
