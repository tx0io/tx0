use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `errors.New("user %s not found")`: `errors.New` takes its text as it is, so the error
/// reads `user %s not found` with the verb in it. `fmt.Errorf` with the value as an
/// argument was meant.
///
/// Reported are calls of `errors.New` whose constant text contains a formatting verb:
/// `%` followed by `v`, `s`, `d`, `q`, `w`, `x`, `t` or `f`, possibly with flags such as
/// `+` or `#` in between. A space after `%`, as in `100% full`, is taken as prose.
pub(crate) struct VerbInErrorsNew(RuleInfo);

impl VerbInErrorsNew {
    pub(crate) fn new() -> Self {
        Self(info(
            "verb-in-errors-new",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the text given to `errors.New` contains a formatting verb, which is printed as it is",
        ))
    }
}

impl Default for VerbInErrorsNew {
    fn default() -> Self {
        Self::new()
    }
}

/// The first formatting verb of a text, such as `%s` or `%+v`.
fn verb(text: &[u8]) -> Option<String> {
    let mut i = 0;
    while i < text.len() {
        if text[i] == b'%' {
            if text.get(i + 1) == Some(&b'%') {
                i += 2;
                continue;
            }
            let flags = text[i + 1..].iter().take_while(|b| matches!(b, b'+' | b'#' | b'-' | b'0')).count();
            let at = i + 1 + flags;
            if text.get(at).is_some_and(|b| b"vsdqwxtf".contains(b)) {
                return Some(String::from_utf8_lossy(&text[i..=at]).into_owned());
            }
        }
        i += 1;
    }
    None
}

impl Rule for VerbInErrorsNew {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"errors") || !cx.text().contains('%') {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"errors", b"New")) {
                continue;
            }
            let [text] = arguments(call)[..] else { continue };
            let Some(value) = scopes.constant_string(text) else { continue };
            if let Some(found) = verb(&value) {
                cx.report(text, format!("`{found}` is printed as it is; `errors.New` does not format"))
                    .note("use `fmt.Errorf` with the value as an argument")
                    .emit();
            }
        }
    }
}
