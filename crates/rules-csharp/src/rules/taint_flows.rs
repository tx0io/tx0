//! Input from HTTP requests that reaches a sink, across methods and files.
//!
//! Each rule is the taint analysis of `tx0-taint` for one kind of sink, with the models of
//! [`crate::flows`]. Input is what the request of ASP.NET Core carries: `Request` and
//! `HttpContext` in a controller or page, and the parameters that model binding fills for
//! an action or a handler. It stays input through string building, formatting,
//! collections, properties and calls of methods of the project, whose flow records the
//! second phase of a check composes. It stops being input when it is parsed as a number,
//! an identifier or a date, encoded for the kind of sink, or checked with a guard such as
//! `Regex.IsMatch`, `Contains` or `Url.IsLocalUrl`.
//!
//! - `sql-query-from-request`: SQL text is built from input, for ADO.NET commands, the raw
//!   SQL methods of Entity Framework Core and Dapper (CWE-89). Values bound as parameters
//!   are fine.
//! - `request-value-in-command`: a process is started with a command or arguments from
//!   input (CWE-78).
//! - `request-path-in-file-access`: a file is opened, written or sent at a path from input
//!   (CWE-22).
//! - `request-url-fetched`: the server connects to an address from input (CWE-918).
//! - `open-redirect`: a redirect goes to a location from input (CWE-601). It replaces the
//!   rule of one method of the same name.
//! - `request-value-in-page`: input is written into a page without encoding, through
//!   `Html.Raw`, `HtmlString` or the response body (CWE-79).
//! - `ldap-filter-from-request`: an LDAP filter or path contains input (CWE-90).
//! - `xpath-from-request`: an `XPath` expression is built from input (CWE-643).
//! - `request-value-deserialized`: input is deserialized by a formatter that creates the
//!   types the data names (CWE-502).
//! - `request-value-in-header`: a response header is set from input (CWE-113).
//! - `request-value-logged`: input is written to a log as it is (CWE-117).

use tx0_config::{Level, Tier};
use tx0_rule::Rule;
use tx0_taint::{Kinds, TaintRule};

use super::info;
use crate::flows::CsResolve;

static RESOLVE: CsResolve = CsResolve;

struct Spec {
    name: &'static str,
    tier: Tier,
    level: Level,
    cwe: &'static str,
    summary: &'static str,
    kind: Kinds,
    what: &'static str,
}

const SPECS: &[Spec] = &[
    Spec {
        name: "sql-query-from-request",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-89",
        summary: "the text of an SQL query is built from a value taken from an HTTP request",
        kind: Kinds::SQL,
        what: "the text of an SQL query",
    },
    Spec {
        name: "request-value-in-command",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-78",
        summary: "a process is started with a command or arguments taken from an HTTP request",
        kind: Kinds::COMMAND,
        what: "a command",
    },
    Spec {
        name: "request-path-in-file-access",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-22",
        summary: "a file is opened, written or included at a path taken from an HTTP request without a check",
        kind: Kinds::PATH,
        what: "a file path",
    },
    Spec {
        name: "request-url-fetched",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-918",
        summary: "a server connects to an address taken from an incoming request without a check",
        kind: Kinds::URL,
        what: "the address of an outgoing connection",
    },
    Spec {
        name: "open-redirect",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-601",
        summary: "an action redirects to a location taken from the request without a check",
        kind: Kinds::REDIRECT,
        what: "a redirect target",
    },
    Spec {
        name: "request-value-in-page",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-79",
        summary: "a value taken from an HTTP request is written into an HTML response without escaping",
        kind: Kinds::HTML,
        what: "an HTML response",
    },
    Spec {
        name: "ldap-filter-from-request",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-90",
        summary: "an LDAP search filter or path contains a value taken from an HTTP request",
        kind: Kinds::LDAP,
        what: "an LDAP filter",
    },
    Spec {
        name: "xpath-from-request",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-643",
        summary: "an XPath expression is built from a value taken from an HTTP request",
        kind: Kinds::XPATH,
        what: "an XPath expression",
    },
    Spec {
        name: "request-value-deserialized",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-502",
        summary: "data taken from an HTTP request is deserialized into objects of classes it names",
        kind: Kinds::DESERIALIZE,
        what: "a deserializer",
    },
    Spec {
        name: "request-value-in-header",
        tier: Tier::Strict,
        level: Level::Warning,
        cwe: "cwe-113",
        summary: "a response header is set from a value taken from an HTTP request",
        kind: Kinds::HEADER,
        what: "a response header",
    },
    Spec {
        name: "request-value-logged",
        tier: Tier::Strict,
        level: Level::Warning,
        cwe: "cwe-117",
        summary: "a value taken from an HTTP request is written to a log as it is",
        kind: Kinds::LOG,
        what: "a log line",
    },
];

pub(super) fn rules() -> Vec<Box<dyn Rule>> {
    SPECS
        .iter()
        .map(|s| {
            let rule = TaintRule::new(
                info(s.name, s.tier, s.level, &["security", s.cwe], s.summary),
                s.kind,
                s.what,
                &RESOLVE,
            );
            Box::new(rule) as Box<dyn Rule>
        })
        .collect()
}
