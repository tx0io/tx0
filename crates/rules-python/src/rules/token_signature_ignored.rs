use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DICT_ENTRY, DICT_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant};
use crate::syntax::{string_value, unparen};

/// `jwt.decode(token, options={"verify_signature": False})`: a token whose signature is
/// not checked can be written by anyone, so the claims in it prove nothing (CWE-347).
///
/// Reported are calls of `PyJWT`'s `jwt.decode` with `verify=False`, as older versions
/// took it, or with `"verify_signature": False` in an `options` dict display.
pub(crate) struct TokenSignatureIgnored(RuleInfo);

impl TokenSignatureIgnored {
    pub(crate) fn new() -> Self {
        Self(info(
            "token-signature-ignored",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-347"],
            "`jwt.decode` is told to skip the signature check",
        ))
    }
}

impl Default for TokenSignatureIgnored {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TokenSignatureIgnored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["jwt.decode"]) {
            let Some(args) = Args::of(call) else { continue };
            let verify_off = args.keyword("verify").and_then(keyword_constant) == Some(Keyword::False);
            let options_off = args.keyword("options").map(unparen).is_some_and(|options| {
                options.kind() == DICT_EXPR
                    && options.children().filter(|e| e.kind() == DICT_ENTRY).any(|entry| {
                        let mut parts = entry.children();
                        let key = parts.next().map(unparen).and_then(string_value);
                        key.is_some_and(|k| k.value == b"verify_signature")
                            && parts.next().and_then(keyword_constant) == Some(Keyword::False)
                    })
            });
            if verify_off || options_off {
                cx.report(call, "this token is decoded without checking its signature")
                    .note("anyone can write a token that passes; keep the signature check on")
                    .emit();
            }
        }
    }
}
