use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, KEYWORD_ARG, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{arguments, builtin_callee, has_unpacked_keywords, keyword};
use crate::scope::Scopes;
use crate::syntax::string_value;

use super::info;

/// Without `encoding=`, `open` decodes text with the locale's encoding, which is UTF-8 on most
/// Linux systems and often cp1252 on Windows, so a file written on one machine may not read
/// on another. Reported are calls of the builtin `open` in text mode, that is without `b` in
/// a literal mode, that give no `encoding` and pass no `**kwargs`.
pub(crate) struct OpenWithoutEncoding(RuleInfo);

impl OpenWithoutEncoding {
    pub(crate) fn new() -> Self {
        Self(info(
            "open-without-encoding",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a file is opened in text mode without an encoding, so it is read with the platform's default",
        ))
    }
}

impl Default for OpenWithoutEncoding {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OpenWithoutEncoding {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if call.first_child().is_none_or(|c| c.text() != b"open") {
                continue;
            }
            let args = arguments(call);
            let positional: Vec<_> = args.iter().filter(|a| a.kind() != KEYWORD_ARG).collect();
            if positional.len() > 3 || keyword(call, b"encoding").is_some() || has_unpacked_keywords(call) {
                continue;
            }
            let mode = keyword(call, b"mode").or_else(|| positional.get(1).map(|m| **m));
            let text_mode = match mode {
                None => true,
                Some(m) if m.kind() == STRING_LIT => {
                    string_value(m).is_some_and(|v| !v.value.contains(&b'b'))
                }
                Some(_) => false,
            };
            if !text_mode {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if builtin_callee(scopes, call) == Some("open") {
                cx.report(
                    call,
                    "this file is opened in text mode without `encoding=`, so the platform decides",
                )
                .emit();
            }
        }
    }
}
