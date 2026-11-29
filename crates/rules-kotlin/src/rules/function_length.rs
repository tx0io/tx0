use tx0_config::{RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::syntax::*;

/// Counts the lines of a function's body on which code starts, leaving out blank lines and
/// lines with only comments. Long functions do several things, which makes them hard to name,
/// test and change. The maximum is the parameter `max`, 60 by default.
pub(crate) struct FunctionLength(RuleInfo);

impl FunctionLength {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-function",
            Tier::Strict,
            &["maintainability"],
            "a function has more lines of code than the configured maximum",
            &[("max", 60, "the most lines of code a function may have")],
        ))
    }
}

impl Default for FunctionLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let text = cx.text();
        let mut found = Vec::new();
        for (decl, name, body) in measured_functions(cx) {
            // A body spans one line more than it has line breaks, and no more lines can hold
            // code; counting the breaks is cheaper than walking the tokens.
            #[allow(clippy::naive_bytecount, reason = "no crates; the compiler vectorizes this count")]
            let breaks = body.text().iter().filter(|b| **b == b'\n').count();
            if breaks < max {
                continue;
            }
            let lines = code_lines(text, body);
            if lines > max && !is_local(decl) {
                found.push((name, lines));
            }
        }
        for (name, lines) in found {
            cx.report(name, format!("`{}` has {lines} lines of code, more than {max}", text_of(name)))
                .note("split it into smaller functions")
                .emit();
        }
    }
}

/// The functions whose size and shape the metrics measure: named functions with a body.
fn measured_functions<'a>(
    cx: &Context<'a>,
) -> impl Iterator<Item = (SyntaxNode<'a>, SyntaxNode<'a>, SyntaxNode<'a>)> + 'a {
    cx.nodes_of(FUN_DECL).filter_map(|decl| Some((decl, decl.child(NAME)?, function_body(decl)?)))
}

/// The number of lines of a node that hold code: lines on which a token starts.
fn code_lines(text: &str, node: SyntaxNode<'_>) -> usize {
    let bytes = text.as_bytes();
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

fn text_of(node: SyntaxNode<'_>) -> String {
    String::from_utf8_lossy(node.text()).into_owned()
}
