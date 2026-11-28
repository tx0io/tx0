use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `strings.TrimLeft(s, "http://")`: the second argument is a set of characters, and
/// `TrimLeft` removes every leading character that is in the set, so it turns
/// `"https://tx0.dev"` into `"s://tx0.dev"` and `"t.go"` into `".go"`. A set that names a
/// character twice is almost always a prefix or suffix written as a set; `TrimPrefix` and
/// `TrimSuffix` remove exactly one.
///
/// The set must be a constant string of the file, and the function `Trim`, `TrimLeft` or
/// `TrimRight` of `strings` or `bytes`, resolved through the imports.
pub(crate) struct TrimCutsetRepeats(RuleInfo);

impl TrimCutsetRepeats {
    pub(crate) fn new() -> Self {
        Self(info(
            "trim-cutset-repeats",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the set of characters given to `Trim`, `TrimLeft` or `TrimRight` repeats a character, as a prefix or suffix would",
        ))
    }
}

impl Default for TrimCutsetRepeats {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrimCutsetRepeats {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["strings", "bytes"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"strings") && !scope::imports(tree, b"bytes") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((package @ (b"strings" | b"bytes"), function @ (b"Trim" | b"TrimLeft" | b"TrimRight"))) =
                called(&scopes, call)
            else {
                continue;
            };
            let args = arguments(call);
            let [_, cutset] = args.as_slice() else { continue };
            let Some(set) = scopes.constant_string(*cutset) else { continue };
            let Some(repeated) = repeated_char(&String::from_utf8_lossy(&set)) else { continue };
            let function =
                format!("{}.{}", String::from_utf8_lossy(package), String::from_utf8_lossy(function));
            let instead = match function.rsplit('.').next() {
                Some("TrimLeft") => "`TrimPrefix` removes a prefix",
                Some("TrimRight") => "`TrimSuffix` removes a suffix",
                _ => "`TrimPrefix` and `TrimSuffix` remove a prefix or a suffix",
            };
            cx.report(*cutset, format!("the set of characters for `{function}` names `{repeated}` twice"))
                .note(format!("`{function}` removes any of the characters in the set; {instead}"))
                .emit();
        }
    }
}

/// The first character that occurs twice in the text.
fn repeated_char(text: &str) -> Option<char> {
    let chars: Vec<char> = text.chars().collect();
    chars.iter().enumerate().find(|(i, c)| chars[..*i].contains(c)).map(|(_, c)| *c)
}
