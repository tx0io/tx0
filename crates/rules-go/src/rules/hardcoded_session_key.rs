use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, called, constant_bytes};

/// `sessions.NewCookieStore([]byte("secret-key"))`: the key signs (and with a second key
/// encrypts) the session cookies, so everyone who can read the source can forge a session
/// for any user, and changing the key means changing the code (CWE-798, CWE-321). The key
/// belongs in the environment or a secret store, read when the program starts.
///
/// Reported is a key argument of `NewCookieStore` or `NewFilesystemStore` of
/// `github.com/gorilla/sessions`, or of `New` of `github.com/gorilla/securecookie`, whose
/// bytes are fixed by the program: a conversion of a constant string, a byte literal or
/// zeros from `make`.
pub(crate) struct HardcodedSessionKey(RuleInfo);

impl HardcodedSessionKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-session-key",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-798"],
            "the key that signs or encrypts session cookies is written in the source",
        ))
    }
}

impl Default for HardcodedSessionKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedSessionKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
            .imports(&["github.com/gorilla/sessions", "github.com/gorilla/securecookie"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let keys_from = match called(&scopes, call) {
                Some(
                    (b"github.com/gorilla/sessions", b"NewCookieStore")
                    | (b"github.com/gorilla/securecookie", b"New"),
                ) => 0,
                Some((b"github.com/gorilla/sessions", b"NewFilesystemStore")) => 1,
                _ => continue,
            };
            let Some(key) = arguments(call).into_iter().skip(keys_from).find(|k| constant_bytes(&scopes, *k))
            else {
                continue;
            };
            cx.report(
                key,
                "this session key is fixed in the source, so anyone who reads it can forge sessions",
            )
            .note("read the key from the environment or a secret store")
            .emit();
        }
    }
}
