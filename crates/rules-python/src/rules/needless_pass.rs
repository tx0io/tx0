use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{BLOCK, PASS_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `pass` in a block that has other statements: `pass` only stands in for a body that
/// would otherwise be empty, and next to real statements, or a docstring, it does nothing.
///
/// The fix removes the `pass` when it stands alone on its line, keeping a comment after
/// it, and is safe.
pub(crate) struct NeedlessPass(RuleInfo);

impl NeedlessPass {
    pub(crate) fn new() -> Self {
        Self(info(
            "needless-pass",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`pass` stands in a block that has other statements",
        ))
    }
}

impl Default for NeedlessPass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NeedlessPass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PASS_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text().as_bytes();
        for stmt in cx.nodes_of(PASS_STMT) {
            let Some(block) = stmt.parent().filter(|b| b.kind() == BLOCK) else { continue };
            if block.children().count() < 2 {
                continue;
            }
            let range = stmt.text_range();
            let (start, end) = (range.start as usize, range.end as usize);
            // The whole line goes when the `pass` is alone on it.
            let line_start = text[..start].iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1);
            let line_end = text[end..].iter().position(|b| *b == b'\n').map_or(text.len(), |p| end + p + 1);
            let first = text[line_start..start].iter().all(u8::is_ascii_whitespace);
            let rest = text[end..line_end].trim_ascii_start();
            let report =
                cx.report(stmt, "this `pass` does nothing next to the other statements of the block");
            // The line goes when the `pass` is alone on it, and a comment after it stays.
            let span = match (first, rest.first()) {
                (true, None) => Some((line_start, line_end)),
                (true, Some(b'#')) => Some((start, end + (text[end..line_end].len() - rest.len()))),
                _ => None,
            };
            let span =
                span.and_then(|(s, e)| Some(Span::new(u32::try_from(s).ok()?, u32::try_from(e).ok()?)));
            match span {
                Some(span) => report
                    .fix(
                        Applicability::Safe,
                        "remove the `pass`",
                        vec![Edit { span, replacement: String::new() }],
                    )
                    .emit(),
                None => report.emit(),
            }
        }
    }
}
