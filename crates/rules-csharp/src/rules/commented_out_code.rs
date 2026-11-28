use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info;

/// Code left in comments is never compiled, so it goes stale while it suggests that it
/// still matters; version control keeps old code better. The rule reports runs of `//`
/// comments in which a line ends with `;`, `{` or `}` and contains code punctuation, once
/// per run. Documentation comments and comments with words such as "e.g." are left alone.
pub(crate) struct CommentedOutCode(RuleInfo);

impl CommentedOutCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "commented-out-code",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a line comment contains code that was switched off",
        ))
    }
}

impl Default for CommentedOutCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommentedOutCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["//"]) {
            return;
        }
        let text = cx.text();
        let mut found = Vec::new();
        // The end of the last comment line seen, and whether its run already has a finding.
        let mut previous: Option<(usize, bool)> = None;
        let mut next_line = 0usize;
        for (at, _) in text.match_indices("//") {
            if at < next_line {
                continue;
            }
            let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
            let line_end = text[at..].find('\n').map_or(text.len(), |i| at + i);
            next_line = line_end;
            if !text[line_start..at].trim().is_empty() {
                continue;
            }
            let continues = previous.is_some_and(|(end, _)| text[end..line_start].trim().is_empty());
            let reported = continues && previous.is_some_and(|(_, reported)| reported);
            let body = &text[at + 2..line_end];
            let doc = body.starts_with('/');
            let code = !doc && !reported && looks_like_code(body.trim());
            if code {
                found.push((at, at + text[at..line_end].trim_end().len()));
            }
            previous = if doc { None } else { Some((line_end, reported || code)) };
        }
        for (start, end) in found {
            let (Ok(start), Ok(end)) = (u32::try_from(start), u32::try_from(end)) else { continue };
            if !crate::syntax::inside_token(cx, start) {
                cx.report_span(
                    Span::new(start, end),
                    String::new(),
                    "this comment holds code that was switched off",
                )
                .emit();
            }
        }
    }
}

fn looks_like_code(body: &str) -> bool {
    let body = body.split(" //").next().unwrap_or(body).trim();
    let ends = body.ends_with(';') || body.ends_with('{') || body == "}";
    let punctuation =
        body.contains('(') || body.contains('=') || body.contains('.') || body == "}" || body.ends_with('{');
    let prose = body.contains("e.g.")
        || body.contains("i.e.")
        || body.starts_with("TODO")
        || body.contains(": ") && !body.contains("::");
    ends && punctuation && !prose && !body.contains("http")
}
