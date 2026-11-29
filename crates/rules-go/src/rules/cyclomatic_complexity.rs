use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{
    AMP_AMP, BLOCK, CASE_CLAUSE, CASE_KW, COMM_CLAUSE, DEFAULT_KW, FOR_KW, FOR_STMT, FUNC_DECL, IDENT, IF_KW,
    IF_STMT, PIPE_PIPE,
};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// Every branch doubles what a reader and a test must consider. Past a point a function
/// has more paths than anyone checks, and splitting it into named steps makes each one
/// testable on its own.
///
/// The complexity is one plus the number of decision points in the function, function
/// literals included: each `if`, `for`, `case` and communication clause other than
/// `default`, and each `&&` and `||`. That is the cyclomatic complexity of the function,
/// counted on its syntax. The maximum is the parameter `max_complexity`, 20 by default.
pub(crate) struct CyclomaticComplexity(RuleInfo);

impl CyclomaticComplexity {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "cyclomatic-complexity",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "a function has more independent paths through it than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_complexity".to_owned(),
            default: ParamValue::Integer(20),
            description: "the highest complexity a function may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for CyclomaticComplexity {
    fn default() -> Self {
        Self::new()
    }
}

/// The first token of each kind of decision: `if`, `for`, `case` and the operators `&&` and
/// `||`.
const DECISION_TOKENS: [tx0_syntax::SyntaxKind; 5] = [IF_KW, FOR_KW, CASE_KW, AMP_AMP, PIPE_PIPE];

impl Rule for CyclomaticComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_complexity")).unwrap_or(usize::MAX);
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(body) = function.child(BLOCK) else { continue };
            // Each decision has a token of its own among these, so the count of the tokens
            // bounds the complexity from above.
            let tokens = body.tree().tokens();
            let bound =
                body.token_ids().filter(|&i| DECISION_TOKENS.contains(&tokens[i as usize].kind)).count();
            if bound < max {
                continue;
            }
            let mut complexity = 1;
            for node in body.descendants() {
                let kind = node.kind();
                let clause = (kind == CASE_CLAUSE || kind == COMM_CLAUSE)
                    && node.first_token().is_some_and(|t| t.kind() != DEFAULT_KW);
                if kind == IF_STMT || kind == FOR_STMT || clause {
                    complexity += 1;
                }
                complexity +=
                    node.child_tokens().filter(|t| t.kind() == AMP_AMP || t.kind() == PIPE_PIPE).count();
            }
            if complexity <= max {
                continue;
            }
            let Some(name) = function.child_token(IDENT) else { continue };
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(function),
                format!("`{shown}` has a complexity of {complexity}, more than {max}"),
            )
            .note("split it into functions that each make fewer decisions")
            .emit();
        }
    }
}
