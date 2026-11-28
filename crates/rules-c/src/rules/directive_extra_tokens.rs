use tx0_c::kind::{
    DIRECTIVE_TOKENS, ELSE_DIRECTIVE, ENDIF_DIRECTIVE, HEADER_NAME, IFDEF_DIRECTIVE, IFNDEF_DIRECTIVE,
    INCLUDE_DIRECTIVE, NAME, STRING_LITERAL, UNDEF_DIRECTIVE,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::directives::word;

/// `#endif DEBUG` or `#ifdef A B`: the standard does not allow tokens after the name of
/// `#ifdef`, `#ifndef` and `#undef`, or after `#else`, `#endif` and an `#include`'s header;
/// compilers warn, ignore them, or reject the file. A comment says the same portably.
pub(crate) struct DirectiveExtraTokens(RuleInfo);

impl DirectiveExtraTokens {
    pub(crate) fn new() -> Self {
        Self(info(
            "directive-extra-tokens",
            Tier::Default,
            Level::Warning,
            &["smell"],
            "a directive is followed by tokens it does not take, outside a comment",
        ))
    }
}

impl Default for DirectiveExtraTokens {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DirectiveExtraTokens {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [
            ELSE_DIRECTIVE,
            ENDIF_DIRECTIVE,
            IFDEF_DIRECTIVE,
            IFNDEF_DIRECTIVE,
            UNDEF_DIRECTIVE,
            INCLUDE_DIRECTIVE,
        ] {
            for directive in cx.nodes_of(kind) {
                let Some(extra) = directive.child(DIRECTIVE_TOKENS) else { continue };
                let complete = match kind {
                    k if k == IFDEF_DIRECTIVE || k == IFNDEF_DIRECTIVE || k == UNDEF_DIRECTIVE => {
                        directive.child(NAME).is_some()
                    }
                    k if k == INCLUDE_DIRECTIVE => directive
                        .child_tokens()
                        .any(|t| t.kind() == HEADER_NAME || t.kind() == STRING_LITERAL),
                    _ => true,
                };
                let ucn = extra.first_token().is_some_and(|t| t.text().starts_with(b"\\"));
                if complete && !ucn && extra.tokens().any(|t| !t.text().is_empty()) {
                    found.push((directive, extra));
                }
            }
        }
        found.sort_by_key(|(d, _)| d.text_range().start);
        for (directive, extra) in found {
            let what = String::from_utf8_lossy(word(directive)).into_owned();
            let tokens = crate::syntax::one_line(cx, extra);
            cx.report(extra, format!("`#{what}` takes no `{tokens}` here"))
                .note("put the text in a comment")
                .emit();
        }
    }
}
