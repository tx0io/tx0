use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, FUNC_DECL, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::code_lines;

/// A function that runs over many screens is hard to hold in mind at once: its variables
/// live long, its cases interleave, and a change in one part affects others in ways that
/// are easy to miss. Splitting it along the steps it takes gives each step a name and a
/// boundary.
///
/// The length is counted in lines of code from the `func` keyword to the closing brace:
/// lines with at least one token, so blank lines and lines with only comments do not count.
/// Function literals count toward the function they are written in. The maximum is the
/// parameter `max_lines`, 100 by default.
pub(crate) struct LongFunction(RuleInfo);

impl LongFunction {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-function",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a function has more lines of code than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_lines".to_owned(),
            default: ParamValue::Integer(100),
            description: "the most lines of code a function may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for LongFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_lines")).unwrap_or(usize::MAX);
        let text = cx.text();
        for function in cx.nodes_of(FUNC_DECL) {
            if function.child(BLOCK).is_none() {
                continue;
            }
            // Each line of code but the last ends in a newline.
            let range = function.text_range();
            let span = &text.as_bytes()[range.start as usize..range.end as usize];
            #[allow(clippy::naive_bytecount)]
            let newlines = span.iter().filter(|&&b| b == b'\n').count();
            if newlines < max {
                continue;
            }
            let lines = code_lines(text, function);
            if lines <= max {
                continue;
            }
            let Some(name) = function.child_token(IDENT) else { continue };
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            let span = name.text_range();
            let symbol = crate::symbol(function);
            cx.report_span(
                tx0_diagnostics::Span::new(span.start, span.end),
                symbol,
                format!("`{shown}` has {lines} lines of code, more than {max}"),
            )
            .emit();
        }
    }
}
