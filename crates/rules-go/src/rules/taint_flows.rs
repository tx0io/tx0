//! Input from HTTP requests that reaches a sink, across functions and files.
//!
//! Each rule is the taint analysis of `tx0-taint` for one kind of sink, with the models of
//! [`crate::taint`]. Input is what a handler's `*http.Request`, gin, echo or fiber context
//! carries; it stays input through string building, formatting and calls of functions of
//! the project, whose flow records the second phase of a check composes. It stops being
//! input when it is converted to a number, escaped for the kind of sink, checked with a
//! guard such as `strings.HasPrefix` or `filepath.IsLocal`, or compared with a constant.
//! Values that pass through calls that neither a model nor the project describes are not
//! followed, so a finding has a complete trace: where the input enters, each call it
//! passes, and the sink.
//!
//! - `request-value-in-command`: a program is run with a name or argument from the
//!   request (CWE-78, CWE-88). Every argument counts, since an argument can be an option.
//! - `request-path-in-file-access`: a file is opened, written or removed at a path from
//!   the request (CWE-22). `filepath.Base`, `filepath.IsLocal`, `filepath.Rel` and a prefix
//!   check end the flow; `filepath.Clean` and `filepath.Join` do not.
//! - `open-redirect`: a redirect goes to a location from the request (CWE-601). A target
//!   that starts with a constant scheme and host, or with a constant path such as
//!   `"/search?"`, stays on a fixed site.
//! - `request-url-fetched`: the server sends a request to an address from the request
//!   (CWE-918). An address that starts with a constant scheme and host only chooses a path
//!   on that host and is left alone.
//! - `sql-query-from-request`: SQL text is built from the request (CWE-89). Values passed
//!   as query arguments are not text of the query and are fine.
//! - `request-value-in-page`: a handler writes a value from the request into a response
//!   that is shown as a page, or marks it as safe HTML with `template.HTML` and its
//!   siblings, or renders it with `text/template` (CWE-79).
//! - `ldap-filter-from-request`: an LDAP search filter contains a value from the request
//!   that `ldap.EscapeFilter` has not escaped (CWE-90).
//! - `request-value-logged`: a value from the request is written to a text log as it is,
//!   so a line break in it forges entries (CWE-117).

use tx0_config::{Level, Tier};
use tx0_rule::Rule;
use tx0_taint::{Kinds, TaintRule};

use super::info;
use crate::taint::GoResolve;

static RESOLVE: GoResolve = GoResolve;

fn rule(
    name: &str,
    tier: Tier,
    cwe: &[&str],
    summary: &str,
    kind: Kinds,
    what: &'static str,
) -> Box<dyn Rule> {
    let mut tags = vec!["security"];
    tags.extend_from_slice(cwe);
    Box::new(
        TaintRule::new(info(name, tier, Level::Warning, &tags, summary), kind, what, &RESOLVE)
            .starts_at_held_readers(),
    )
}

pub(super) fn rules() -> Vec<Box<dyn Rule>> {
    vec![
        rule(
            "request-value-in-command",
            Tier::Recommended,
            &["cwe-78", "cwe-88"],
            "a program is run with a name or argument taken from an HTTP request without a check",
            Kinds::COMMAND,
            "a command",
        ),
        rule(
            "request-path-in-file-access",
            Tier::Recommended,
            &["cwe-22"],
            "a file is opened, written or removed at a path taken from an HTTP request without a check",
            Kinds::PATH,
            "a file path",
        ),
        rule(
            "open-redirect",
            Tier::Recommended,
            &["cwe-601"],
            "a handler redirects to a location taken from the request without a check",
            Kinds::REDIRECT,
            "a redirect target",
        ),
        rule(
            "request-url-fetched",
            Tier::Recommended,
            &["cwe-918"],
            "a server sends a request to an address taken from an incoming request without a check",
            Kinds::URL,
            "the address of an outgoing request",
        ),
        rule(
            "sql-query-from-request",
            Tier::Recommended,
            &["cwe-89"],
            "the text of an SQL query is built from a value taken from an HTTP request",
            Kinds::SQL,
            "the text of an SQL query",
        ),
        rule(
            "request-value-in-page",
            Tier::Recommended,
            &["cwe-79"],
            "a value taken from an HTTP request is written into an HTML response without escaping",
            Kinds::HTML,
            "an HTML response",
        ),
        rule(
            "ldap-filter-from-request",
            Tier::Recommended,
            &["cwe-90"],
            "an LDAP search filter contains a value taken from an HTTP request without escaping",
            Kinds::LDAP,
            "an LDAP filter",
        ),
        rule(
            "request-value-logged",
            Tier::Strict,
            &["cwe-117"],
            "a value taken from an HTTP request is written to a text log as it is",
            Kinds::LOG,
            "a log line",
        ),
    ]
}
