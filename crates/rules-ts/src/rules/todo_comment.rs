use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{comments, info};

/// `TODO` and `FIXME` mark work that was left for later. Listing them keeps that work
/// visible instead of letting it age in the code unnoticed.
///
/// A comment is reported when it contains `TODO`, `FIXME` or `XXX` as a word in upper
/// case. The level is a note, since such a comment is a reminder rather than a defect.
pub(crate) struct TodoComment(RuleInfo);

impl TodoComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "todo-comment",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment marks unfinished work with TODO, FIXME or XXX",
        ))
    }
}

impl Default for TodoComment {
    fn default() -> Self {
        Self::new()
    }
}

/// The marker a comment contains as a word, if any.
fn marker(text: &str) -> Option<&'static str> {
    let words = text.split(|c: char| !c.is_ascii_alphanumeric());
    for word in words {
        for marker in ["TODO", "FIXME", "XXX"] {
            if word == marker {
                return Some(marker);
            }
        }
    }
    None
}

impl Rule for TodoComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for comment in comments::all(cx) {
            if let Some(marker) = marker(comment.text) {
                cx.report_span(
                    comment.span,
                    crate::symbol(comment.next),
                    format!("this comment marks unfinished work with `{marker}`"),
                )
                .emit();
            }
        }
    }
}
