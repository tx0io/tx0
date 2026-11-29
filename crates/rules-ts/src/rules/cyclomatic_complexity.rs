use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    AMP2, AMP2_EQ, ASSIGN_EXPR, BINARY_EXPR, CASE_CLAUSE, CATCH_CLAUSE, CONDITIONAL_EXPR, DO_STMT,
    FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, IF_STMT, PIPE2, PIPE2_EQ, QUESTION2, QUESTION2_EQ, WHILE_STMT,
};

use super::{info, shape};

/// Each decision in a function adds a path through it that a reader has to follow and a
/// test has to cover. A function with many of them is hard to understand and to test
/// fully.
///
/// The count starts at one for the function and adds one for each `if`, conditional
/// expression, loop, `case` clause and `catch` clause, and for each `&&`, `||` and `??`,
/// including their assignment forms, since each of them may skip code. A `default` clause
/// and an `else` do not add a path of their own. Nested functions are counted on their own
/// and not toward the function around them. The limit is the parameter `max` (20 by
/// default).
pub(crate) struct CyclomaticComplexity(RuleInfo);

impl CyclomaticComplexity {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "cyclomatic-complexity",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "a function has more decision points than the configured maximum",
        );
        info.params = vec![shape::integer_param("max", 20, "the most paths through a function")];
        Self(info)
    }
}

impl Default for CyclomaticComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CyclomaticComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        let functions: Vec<_> = shape::functions(cx).collect();
        for function in functions {
            let Some(body) = shape::body(function) else { continue };
            let count = 1 + decisions(body);
            if count <= max {
                continue;
            }
            let Some(head) = shape::head(function) else { continue };
            let message =
                format!("{} has {count} paths through it, more than {max}", shape::function_label(function));
            cx.report_span(shape::span_of(head), crate::symbol(function), message).emit();
        }
    }
}

/// The decisions in a function body, without those of nested functions.
pub(super) fn decisions(body: SyntaxNode<'_>) -> usize {
    if shape::is_function(body) {
        return 0;
    }
    let mut count = usize::from(is_decision(body));
    shape::walk(body, &shape::is_function, &mut |node| count += usize::from(is_decision(node)));
    count
}

fn is_decision(node: SyntaxNode<'_>) -> bool {
    let kind = node.kind();
    if [
        IF_STMT,
        CONDITIONAL_EXPR,
        FOR_STMT,
        FOR_IN_STMT,
        FOR_OF_STMT,
        WHILE_STMT,
        DO_STMT,
        CASE_CLAUSE,
        CATCH_CLAUSE,
    ]
    .contains(&kind)
    {
        return true;
    }
    (kind == BINARY_EXPR || kind == ASSIGN_EXPR)
        && node
            .child_tokens()
            .any(|t| [AMP2, PIPE2, QUESTION2, AMP2_EQ, PIPE2_EQ, QUESTION2_EQ].contains(&t.kind()))
}
