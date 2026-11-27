use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{
    IMPORT_DECL, JSX_TEXT, NO_SUBST_TEMPLATE, REGEX, STRING, TEMPLATE_HEAD, TEMPLATE_MIDDLE, TEMPLATE_TAIL,
};

use super::{info, shape};

/// Lines that run past the edge of an editor or a side-by-side diff are hard to read and
/// to review.
///
/// The length is counted in characters. A line is left alone when the part past the limit
/// is inside a string, template, regular expression, JSX text or comment, which often
/// cannot be broken without changing it, as for a URL; and so are import declarations. The
/// limit is the parameter `max` (180 characters by default).
pub(crate) struct LineLength(RuleInfo);

impl LineLength {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "line-length",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a line is longer than the configured maximum",
        );
        info.params = vec![shape::integer_param("max", 180, "the most characters on a line")];
        Self(info)
    }
}

impl Default for LineLength {
    fn default() -> Self {
        Self::new()
    }
}

const LITERALS: [tx0_syntax::SyntaxKind; 7] =
    [STRING, NO_SUBST_TEMPLATE, TEMPLATE_HEAD, TEMPLATE_MIDDLE, TEMPLATE_TAIL, REGEX, JSX_TEXT];

impl Rule for LineLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        let lines = shape::lines(cx);
        let text = cx.text();
        let tree = cx.tree();
        for line in 0..lines.count() {
            let (start, end) = lines.range(line, text.len());
            if end - start <= max {
                continue;
            }
            let content = text.get(start..end).unwrap_or("").trim_end_matches('\r');
            let Some((cut, _)) = content.char_indices().nth(max) else { continue };
            let at = u32::try_from(start + cut).unwrap_or(u32::MAX);
            let token = tree.token_at_offset(at);
            if token.text_range().start > at || LITERALS.contains(&token.kind()) {
                continue;
            }
            let node = token.parent();
            if node.ancestors().chain(std::iter::once(node)).any(|n| n.kind() == IMPORT_DECL) {
                continue;
            }
            let indent = content.len() - content.trim_start().len();
            let span = Span::new(
                u32::try_from(start + indent).unwrap_or(u32::MAX),
                u32::try_from(start + content.len()).unwrap_or(u32::MAX),
            );
            cx.report_span(span, crate::symbol(node), format!("this line is longer than {max} characters"))
                .emit();
        }
    }
}
