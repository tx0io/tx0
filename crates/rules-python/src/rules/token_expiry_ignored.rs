use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DICT_ENTRY, DICT_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant};
use crate::syntax::{string_value, unparen};

/// `jwt.decode(token, key, algorithms=["HS256"], options={"verify_exp": False})`: the
/// expiry is what limits how long a stolen or leaked token works. Without the check, a
/// token stays valid for good, also after the user logged out or lost access (CWE-613).
///
/// Reported are `"verify_exp": False` entries in an `options` dict display given to
/// `PyJWT`'s `jwt.decode`. Test files are left alone.
pub(crate) struct TokenExpiryIgnored(RuleInfo);

impl TokenExpiryIgnored {
    pub(crate) fn new() -> Self {
        Self(info(
            "token-expiry-ignored",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-613"],
            "a JSON web token is decoded without checking its expiry",
        ))
    }
}

impl Default for TokenExpiryIgnored {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TokenExpiryIgnored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("verify_exp") || cx.in_test_file() {
            return;
        }
        let mut scopes = None;
        let mut found = Vec::new();
        for (call, _) in calls_named(cx, &mut scopes, &["jwt.decode", "jwt.api_jwt.decode"]) {
            let Some(options) = Args::of(call).and_then(|a| a.keyword("options")).map(unparen) else {
                continue;
            };
            if options.kind() != DICT_EXPR {
                continue;
            }
            found.extend(
                options
                    .children()
                    .filter(|e| e.kind() == DICT_ENTRY)
                    .filter(|e| turns_off(*e, b"verify_exp")),
            );
        }
        for entry in found {
            cx.report(entry, "this token is accepted however long ago it expired")
                .note("keep the expiry check; allow for clock differences with `leeway`")
                .emit();
        }
    }
}

/// Whether a dict entry sets the option `name` to `False`.
fn turns_off(entry: SyntaxNode<'_>, name: &[u8]) -> bool {
    let mut parts = entry.children();
    let key = parts.next().map(unparen).and_then(string_value);
    key.is_some_and(|k| k.value == name) && parts.next().and_then(keyword_constant) == Some(Keyword::False)
}
