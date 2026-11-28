use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `errors.New("Connection failed.")`: error messages are usually embedded in others, as
/// in `fmt.Errorf("sync: %w", err)`, which reads well only when each part starts in lower
/// case and has no punctuation or line break at its end. Go's own packages write them that
/// way, and so does most Go code.
///
/// The message must be a constant string of the file given to `errors.New` or as the format
/// of `fmt.Errorf`. A first word that is capitalized because it is a name, an acronym or an
/// identifier, recognized by a second capital letter, a digit or an underscore in it, is
/// left alone, and so is a message that ends in `...`.
pub(crate) struct ErrorMessageStyle(RuleInfo);

impl ErrorMessageStyle {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-message-style",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an error message starts with a capital letter or ends with punctuation or a newline",
        ))
    }
}

impl Default for ErrorMessageStyle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorMessageStyle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["errors", "fmt"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"errors") && !scope::imports(tree, b"fmt") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(called(&scopes, call), Some((b"errors", b"New") | (b"fmt", b"Errorf"))) {
                continue;
            }
            let Some(message) = arguments(call).first().copied() else { continue };
            let Some(text) = scopes.constant_string(message) else { continue };
            let text = String::from_utf8_lossy(&text).into_owned();
            let problem = if capitalized(&text) {
                "starts with a capital letter"
            } else if text.ends_with('\n') {
                "ends with a newline"
            } else if text.ends_with(['.', '!', ':']) && !text.ends_with("...") {
                "ends with punctuation"
            } else {
                continue;
            };
            cx.report(message, format!("the error message {problem}"))
                .note("error messages are often embedded in others, so they start in lower case and end without punctuation")
                .emit();
        }
    }
}

/// Whether the first word is capitalized like an ordinary word, not like a name such as
/// `HTTP`, `IPv4` or `ReadFile`.
fn capitalized(text: &str) -> bool {
    let word = text.split(|c: char| c.is_whitespace() || c == ':' || c == ',').next().unwrap_or("");
    let mut chars = word.chars();
    let Some(first) = chars.next() else { return false };
    let rest: Vec<char> = chars.collect();
    first.is_ascii_uppercase()
        && !rest.is_empty()
        && rest.iter().all(|c| c.is_ascii_lowercase() || *c == '\'')
}
