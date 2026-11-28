use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, STRING_LIT};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named, imports_from, method_call};
use crate::syntax::{string_value, unparen};

use super::info;

/// A simple bind without credentials, or with a user but an empty password, is treated by many
/// servers as an anonymous bind that succeeds, so code that thinks it authenticated a user
/// did not. Checked are `simple_bind`, `simple_bind_s` and `bind_s` of `python-ldap`, and
/// `ldap3.Connection` without a user or with `authentication=ANONYMOUS`.
pub(crate) struct LdapAnonymousBind(RuleInfo);

impl LdapAnonymousBind {
    pub(crate) fn new() -> Self {
        Self(info(
            "ldap-anonymous-bind",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-287"],
            "an LDAP connection binds anonymously or with an empty password, so the directory is used without authentication",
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
        if !cx.text().contains("ldap") {
            return;
        }
        if imports_from(cx, "ldap") {
            for call in cx.nodes_of(CALL_EXPR) {
                let Some((_, method)) = method_call(call) else { continue };
                if !matches!(method, b"simple_bind" | b"simple_bind_s" | b"bind_s") {
                    continue;
                }
                let Some(args) = Args::of(call) else { continue };
                let empty = |v: tx0_syntax::SyntaxNode<'_>| {
                    let v = unparen(v);
                    v.kind() == STRING_LIT && string_value(v).is_some_and(|s| s.value.is_empty())
                };
                let anonymous = args.positional.is_empty() && args.keywords.is_empty() && !args.unpacked
                    || args.get(1, "cred").is_some_and(empty);
                if anonymous {
                    cx.report(call, "this bind sends no password, which servers treat as anonymous").emit();
                }
            }
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["ldap3.Connection"]) {
            let Some(args) = Args::of(call) else { continue };
            let anonymous = args.keyword("authentication").is_some_and(|a| a.text().ends_with(b"ANONYMOUS"))
                || args.get(1, "user").is_none() && !args.unpacked;
            if anonymous {
                cx.report(call, "this connection binds without a user").emit();
            }
        }
    }
}
