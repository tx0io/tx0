use tx0_rule::Context;

use super::report_input;
use crate::syntax::calls;

rule! {
    /// `ldap_search($conn, $base, "(uid=$_GET[user])")`: a search filter or base built from
    /// what the request sent lets the sender change the query with `*`, `)` and `(`, and
    /// read or match entries they should not. `ldap_escape` with `LDAP_ESCAPE_FILTER`
    /// makes a value safe.
    LdapFilterFromRequest,
    "ldap-filter-from-request",
    Default,
    Error,
    ["security", "cwe-90"],
    "an LDAP filter or base is built from request input",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("ldap_") {
        return;
    }
    let sinks: Vec<_> = calls(cx)
        .filter(|c| matches!(c.name(), "ldap_search" | "ldap_list" | "ldap_read"))
        .flat_map(|c| [c.arg(1), c.arg(2)].into_iter().flatten().map(move |a| (c.node, a)))
        .collect();
    for (call, arg) in sinks {
        report_input(cx, call, arg, "the LDAP query", "escape values with `ldap_escape`");
    }
}
