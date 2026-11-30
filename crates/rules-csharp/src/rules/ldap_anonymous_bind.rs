use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ATTRIBUTE, MEMBER_ACCESS};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{text_has, uses_namespace};

/// A directory connection that binds anonymously or without authentication lets the program
/// read, and with a permissive server change, entries as nobody in particular; whatever the
/// program shows from the directory can then come from anyone who can reach it. Basic
/// authentication sends the password in clear text. Directory connections authenticate with
/// `Negotiate`, Kerberos or `Secure` binding, over TLS where possible.
///
/// Reported are `AuthenticationTypes.None` and `AuthenticationTypes.Anonymous` of
/// `System.DirectoryServices` and `AuthType.Anonymous` and `AuthType.Basic` of
/// `System.DirectoryServices.Protocols`, in files that import one of them, outside attributes.
pub(crate) struct LdapAnonymousBind(RuleInfo);

impl LdapAnonymousBind {
    pub(crate) fn new() -> Self {
        Self(info(
            "ldap-anonymous-bind",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-287"],
            "a directory connection binds anonymously or with a clear text password",
        ))
    }
}

impl Default for LdapAnonymousBind {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LdapAnonymousBind {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["AuthenticationTypes.", "AuthType."])
            || !uses_namespace(cx, "System.DirectoryServices")
        {
            return;
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            if access.ancestors().any(|a| a.kind() == ATTRIBUTE) {
                continue;
            }
            let text = access.text();
            let message =
                if text.ends_with(b"AuthenticationTypes.None") || text.ends_with(b"AuthType.Anonymous") {
                    "the directory connection does not authenticate"
                } else if text.ends_with(b"AuthenticationTypes.Anonymous") {
                    "the directory connection binds anonymously"
                } else if text.ends_with(b"AuthType.Basic") {
                    "the directory connection sends the password in clear text"
                } else {
                    continue;
                };
            cx.report(access, message)
                .note("bind with `Negotiate`, Kerberos or `Secure`, over TLS where possible")
                .emit();
        }
    }
}
