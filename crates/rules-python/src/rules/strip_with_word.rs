use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, CALL_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::method_call;
use crate::syntax::string_value;

use super::info;

/// `name.lstrip("user_")` does not remove the prefix `user_`: `lstrip`, `rstrip` and
/// `strip` take a set of characters and remove any of them, so `"user_rest".lstrip("user_")`
/// is `"t"`. `removeprefix` and `removesuffix`, since Python 3.9, remove a string.
///
/// Reported are calls with one string literal that reads as a word rather than a set: at
/// least three letters or digits, not all of them digits, not in alphabetical order, no
/// blank, and fewer than ten characters, as in `lstrip("PREFIX_")`, `rstrip(".txt")` or
/// `lstrip("http://")`. Sets such as `strip(" \t\n")`, `rstrip("/")`, `lstrip("0")` or
/// `rstrip("ipz")` are left alone.
pub(crate) struct StripWithWord(RuleInfo);

impl StripWithWord {
    pub(crate) fn new() -> Self {
        Self(info(
            "strip-with-word",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`lstrip`, `rstrip` or `strip` is given a word, but removes any of its characters",
        ))
    }
}

impl Default for StripWithWord {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StripWithWord {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["strip("])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, name)) = method_call(call) else { continue };
            let instead = match name {
                b"lstrip" => "removeprefix",
                b"rstrip" => "removesuffix",
                b"strip" => "removeprefix and removesuffix",
                _ => continue,
            };
            let Some(args) = call.child(ARG_LIST) else { continue };
            let mut children = args.children();
            let (Some(arg), None) = (children.next(), children.next()) else { continue };
            let Some(value) = string_value(arg) else { continue };
            if !word(&value.value) {
                continue;
            }
            let method = String::from_utf8_lossy(name).into_owned();
            let text = String::from_utf8_lossy(&value.value).into_owned();
            cx.report(
                arg,
                format!("`{method}` removes any of the characters of \"{text}\", not the string itself"),
            )
            .note(format!("to remove the string, use `{instead}`"))
            .emit();
        }
    }
}

/// Whether the characters given to a strip method read as a word rather than a set.
fn word(chars: &[u8]) -> bool {
    let letters: Vec<u8> =
        chars.iter().filter(|c| c.is_ascii_alphanumeric()).map(u8::to_ascii_lowercase).collect();
    letters.len() >= 3
        && chars.len() < 10
        && !letters.iter().all(u8::is_ascii_digit)
        && !letters.is_sorted()
        && !chars.iter().any(u8::is_ascii_whitespace)
}
