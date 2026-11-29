use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_csharp::kind::{
    CONSTRUCTOR_DECL, CONVERSION_DECL, DESTRUCTOR_DECL, METHOD_DECL, NAME, OPERATOR_DECL,
};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{code_lines, name_text};

/// A method that runs over many screens is hard to hold in mind at once: its variables live
/// long, its cases interleave, and a change in one part affects others in ways that are easy
/// to miss. Splitting it along its steps gives each step a name.
///
/// The length is counted in lines of code of the whole declaration: lines with at least one
/// token, so blank lines and lines with only comments do not count. Lambdas and local
/// functions count toward the member they are written in. The maximum is the parameter
/// `max_lines`, 80 by default.
pub(crate) struct LongMethod(RuleInfo);

impl LongMethod {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-method",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a method has more lines of code than the configured maximum",
        );
        info.params = vec![Param::new(
            "max_lines",
            ParamValue::Integer(80),
            "the most lines of code a method may have",
        )];
        Self(info)
    }
}

impl Default for LongMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_lines")).unwrap_or(usize::MAX);
        let text = cx.text();
        for kind in [METHOD_DECL, CONSTRUCTOR_DECL, OPERATOR_DECL, CONVERSION_DECL, DESTRUCTOR_DECL] {
            for decl in cx.nodes_of(kind) {
                // No more lines can hold code than the node spans; counting its line breaks
                // is cheaper than walking the tokens.
                #[allow(clippy::naive_bytecount, reason = "no crates; the compiler vectorizes this count")]
                let breaks = decl.text().iter().filter(|b| **b == b'\n').count();
                if breaks < max {
                    continue;
                }
                let lines = code_lines(text, decl);
                if lines <= max {
                    continue;
                }
                let shown = if kind == CONSTRUCTOR_DECL || kind == DESTRUCTOR_DECL || kind == METHOD_DECL {
                    name_text(decl)
                } else {
                    "operator".to_owned()
                };
                let anchor = decl.child(NAME).unwrap_or(decl);
                let range = anchor.text_range();
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(decl),
                    format!("`{shown}` has {lines} lines of code, more than {max}"),
                )
                .emit();
            }
        }
    }
}
