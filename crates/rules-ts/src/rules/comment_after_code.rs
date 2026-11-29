use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::comments;
use super::info;

/// Comments at the end of lines are pushed out of view by long code, get separated from it
/// when the line is reformatted, and leave little room. A comment on its own line above
/// the code avoids that. This is a convention, which is why the rule is only in the `all` tier.
///
/// Reported are `//` comments that follow code on the same line, except directives such as
/// `eslint-disable-line`, `@ts-expect-error` and `prettier-ignore`, and type annotations
/// of Flow.
pub(crate) struct CommentAfterCode(RuleInfo);

impl CommentAfterCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "comment-after-code",
            Tier::All,
            Level::Note,
            &["style"],
            "a comment follows code on the same line",
        ))
    }
}

impl Default for CommentAfterCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommentAfterCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        for comment in comments::all(cx) {
            if !comment.text.starts_with("//") {
                continue;
            }
            let start = comment.span.start as usize;
            let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
            if text[line_start..start].trim().is_empty() {
                continue;
            }
            let body = comment.text.trim_start_matches('/').trim();
            if [
                "eslint",
                "@ts-",
                "prettier",
                "istanbul",
                "c8 ",
                "tx0",
                "noinspection",
                "jshint",
                "biome",
                "#region",
                "#endregion",
                "want ",
            ]
            .iter()
            .any(|d| body.starts_with(d))
            {
                continue;
            }
            cx.report_span(comment.span, String::new(), "this comment follows code on the same line").emit();
        }
    }
}
