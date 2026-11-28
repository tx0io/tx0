use tx0_c::kind::{HEADER_NAME, INCLUDE_DIRECTIVE, STRING_LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `#include "sys\types.h"`: a backslash, a `'`, a `"` inside `<...>`, `/*` or `//` in the
/// name of a header has undefined behaviour. A backslash as a path separator works only on
/// some systems; `/` works everywhere.
pub(crate) struct HeaderNameUndefinedCharacter(RuleInfo);

impl HeaderNameUndefinedCharacter {
    pub(crate) fn new() -> Self {
        Self(info(
            "header-name-undefined-character",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the name in an `#include` holds a backslash, a quote or a comment opener, which is undefined",
        ))
    }
}

impl Default for HeaderNameUndefinedCharacter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HeaderNameUndefinedCharacter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(INCLUDE_DIRECTIVE).collect();
        for directive in found {
            let Some(name) =
                directive.child_tokens().find(|t| t.kind() == HEADER_NAME || t.kind() == STRING_LITERAL)
            else {
                continue;
            };
            let text = name.text();
            if text.len() < 2 {
                continue;
            }
            let inner = &text[1..text.len() - 1];
            let angle = text[0] == b'<';
            let bad = if inner.contains(&b'\\') {
                "a backslash"
            } else if inner.contains(&b'\'') {
                "a `'`"
            } else if angle && inner.contains(&b'"') {
                "a `\"`"
            } else if inner.windows(2).any(|w| w == b"/*" || w == b"//") {
                "a comment opener"
            } else {
                continue;
            };
            let shown = String::from_utf8_lossy(text).into_owned();
            cx.report(directive, format!("the header name {shown} holds {bad}, which is undefined"))
                .note("separate directories with `/`")
                .emit();
        }
    }
}
