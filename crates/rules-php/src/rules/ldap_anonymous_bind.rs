use tx0_rule::Context;

use crate::syntax::{calls, literal_keyword, string_value};

rule! {
    /// `ldap_bind($conn)` or `ldap_bind($conn, $dn, '')`: without a password the server
    /// binds anonymously, or, with an empty password, many servers accept the bind as
    /// anonymous and the code goes on as if the user had been authenticated.
    LdapAnonymousBind,
    "ldap-anonymous-bind",
    Default,
    Error,
    ["security", "cwe-287"],
    "an LDAP bind is made without a password",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("ldap_bind") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| c.name() == "ldap_bind" && !c.has_unusual_args())
        .filter(|c| match c.arg(2) {
            None => true,
            Some(password) => {
                string_value(password).is_some_and(|s| s.is_empty()) || literal_keyword(password).is_some()
            }
        })
        .map(|c| c.node)
        .collect();
    for node in found {
        cx.report(node, "this LDAP bind has no password")
            .note("bind with credentials, and reject empty passwords")
            .emit();
    }
}
