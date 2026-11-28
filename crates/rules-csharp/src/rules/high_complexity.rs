use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_csharp::kind::{
    ACCESSOR, BINARY_EXPR, CASE_LABEL, CATCH_CLAUSE, CONDITIONAL_EXPR, CONSTRUCTOR_DECL, DO_STMT, FOR_STMT,
    FOREACH_STMT, IF_STMT, METHOD_DECL, NAME, OPERATOR_DECL, SWITCH_ARM, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{name_text, operation};

/// The cyclomatic complexity counts the independent paths through a method: one, plus one
/// for each `if`, loop, `case` label, `catch`, `&&`, `||`, `??`, conditional expression and
/// switch expression arm. Each path needs its own test, and many paths make a method hard to
/// change safely. Lambdas and local functions count toward the member they are written in.
/// The maximum is the parameter `max_complexity`, 15 by default.
pub(crate) struct HighComplexity(RuleInfo);

impl HighComplexity {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "high-complexity",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a method has more independent paths than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_complexity".to_owned(),
            default: ParamValue::Integer(15),
            description: "the highest cyclomatic complexity a method may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for HighComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HighComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_complexity")).unwrap_or(usize::MAX);
        for kind in [METHOD_DECL, CONSTRUCTOR_DECL, OPERATOR_DECL, ACCESSOR] {
            for decl in cx.nodes_of(kind) {
                let complexity = 1 + decl.descendants().filter(|n| decision(*n)).count();
                if complexity > max {
                    let name = if kind == ACCESSOR { crate::symbol(decl) } else { name_text(decl) };
                    cx.report(
                        decl.child(NAME).unwrap_or(decl),
                        format!("`{name}` has a cyclomatic complexity of {complexity}, more than {max}"),
                    )
                    .emit();
                }
            }
        }
    }
}

/// Whether a node adds a path.
fn decision(node: SyntaxNode<'_>) -> bool {
    let kind = node.kind();
    if [
        IF_STMT,
        WHILE_STMT,
        DO_STMT,
        FOR_STMT,
        FOREACH_STMT,
        CASE_LABEL,
        CATCH_CLAUSE,
        CONDITIONAL_EXPR,
        SWITCH_ARM,
    ]
    .contains(&kind)
    {
        return true;
    }
    kind == BINARY_EXPR && operation(node).is_some_and(|o| matches!(o.operator, "&&" | "||" | "??"))
}
