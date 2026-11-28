use tx0_config::{RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info_with;

/// A long lambda is a function without a name: it cannot be read, tested or reused on its
/// own. Lines of code are lines on which a token starts. The maximum is the parameter
/// `max`, 40 by default. Lambdas that are the body of a builder used as a whole file, such
/// as a Gradle script block, are counted too.
pub(crate) struct LongLambda(RuleInfo);

impl LongLambda {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-lambda",
            Tier::Strict,
            &["maintainability"],
            "a lambda has more lines of code than the configured maximum",
            &[("max", 40, "the most lines of code a lambda may have")],
        ))
    }
}

impl Default for LongLambda {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongLambda {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let source = cx.text().as_bytes();
        let mut found = Vec::new();
        let mut newlines: Option<Vec<usize>> = None;
        for lambda in cx.nodes_of(LAMBDA_EXPR) {
            // A quick upper bound first: the lines the lambda spans, from an index of the line
            // breaks made once per file.
            let range = lambda.text_range();
            let breaks = newlines.get_or_insert_with(|| {
                source.iter().enumerate().filter(|(_, b)| **b == b'\n').map(|(i, _)| i).collect()
            });
            let lines_before = |offset: usize| breaks.partition_point(|b| *b < offset);
            let spanned = lines_before(range.end as usize) - lines_before(range.start as usize) + 1;
            if spanned <= max {
                continue;
            }
            let lines = code_lines(source, lambda);
            if lines > max {
                found.push((lambda, lines));
            }
        }
        for (lambda, lines) in found {
            let at = lambda.first_token().map_or(lambda.text_range().start, |t| t.text_range().start);
            cx.report_span(
                tx0_diagnostics::Span::new(at, at + 1),
                crate::symbol(lambda),
                format!("the lambda has {lines} lines of code, more than {max}"),
            )
            .note("move its body into a named function")
            .emit();
        }
    }
}

/// The number of lines of a node on which a token starts.
fn code_lines(bytes: &[u8], node: tx0_syntax::SyntaxNode<'_>) -> usize {
    let mut lines = 0;
    let mut previous: Option<usize> = None;
    for token in node.tokens() {
        let start = token.text_range().start as usize;
        if token.text_range().is_empty() {
            continue;
        }
        if previous.is_none_or(|p| bytes[p..start].contains(&b'\n')) {
            lines += 1;
        }
        previous = Some(start);
    }
    lines
}
