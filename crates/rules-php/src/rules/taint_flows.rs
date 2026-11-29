//! Input from HTTP requests that reaches a sink, across functions and files.
//!
//! Each rule is the taint analysis of `tx0-taint` for one kind of sink, with the models of
//! [`crate::flows`]. Input is what the superglobals and the request objects of Laravel and
//! Symfony carry; it stays input through string building, arrays, `sprintf` and calls of
//! functions and methods of the project, whose flow records the second phase of a check
//! composes. It stops being input when it is converted to a number, escaped for the kind
//! of sink, or checked with a guard such as `is_numeric`, `in_array` or `preg_match`.
//!
//! The rules of one function in this pack (`sql-from-request`, `command-from-request`
//! and the others) already report input that reaches a sink in the function that reads
//! it. Most rules here report only flows that pass through a call of the project, so a
//! flow is reported once. `ldap-filter-from-request` and `xpath-from-request` report every
//! flow: they replace the rules of one function of the same name.
//!
//! - `sql-query-from-request`: SQL text is built from input (CWE-89).
//! - `request-value-in-command`: a command is run from input (CWE-78).
//! - `request-path-in-file-access`: a file is opened, written or included at a path from
//!   input (CWE-22).
//! - `request-url-fetched`: the server connects to an address from input (CWE-918).
//! - `open-redirect`: a redirect goes to a location from input (CWE-601).
//! - `request-value-in-page`: input is written into the page without escaping (CWE-79).
//! - `ldap-filter-from-request`: an LDAP filter or base contains input (CWE-90).
//! - `xpath-from-request`: an `XPath` expression is built from input (CWE-643).
//! - `request-value-deserialized`: input is passed to `unserialize` (CWE-502).
//! - `request-value-logged`: input is written to a log as it is (CWE-117).
//!
//! PHP refuses header values with line breaks, so there is no rule for response headers.

use tx0_config::{Level, Tier};
use tx0_rule::Rule;
use tx0_taint::{Kinds, TaintRule};

use super::info;
use crate::flows::PhpResolve;

static RESOLVE: PhpResolve = PhpResolve;

struct Spec {
    name: &'static str,
    tier: Tier,
    level: Level,
    cwe: &'static str,
    summary: &'static str,
    kind: Kinds,
    what: &'static str,
    /// Whether a rule of one function already reports flows inside one function.
    across_only: bool,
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
        across_only: true,
    },
    Spec {
        name: "request-value-in-command",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-78",
        summary: "a command is run with a value taken from an HTTP request",
        kind: Kinds::COMMAND,
        what: "a command",
        across_only: true,
    },
    Spec {
        name: "request-path-in-file-access",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-22",
        summary: "a file is opened, written or included at a path taken from an HTTP request without a check",
        kind: Kinds::PATH,
        what: "a file path",
        across_only: true,
    },
    Spec {
        name: "request-url-fetched",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-918",
        summary: "a server connects to an address taken from an incoming request without a check",
        kind: Kinds::URL,
        what: "the address of an outgoing connection",
        across_only: true,
    },
    Spec {
        name: "open-redirect",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-601",
        summary: "a script redirects to a location taken from the request without a check",
        kind: Kinds::REDIRECT,
        what: "a redirect target",
        across_only: true,
    },
    Spec {
        name: "request-value-in-page",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-79",
        summary: "a value taken from an HTTP request is written into an HTML response without escaping",
        kind: Kinds::HTML,
        what: "an HTML response",
        across_only: true,
    },
    Spec {
        name: "ldap-filter-from-request",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-90",
        summary: "an LDAP filter or base is built from request input",
        kind: Kinds::LDAP,
        what: "an LDAP filter",
        across_only: false,
    },
    Spec {
        name: "xpath-from-request",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-643",
        summary: "an XPath expression is built from request input",
        kind: Kinds::XPATH,
        what: "an XPath expression",
        across_only: false,
    },
    Spec {
        name: "request-value-deserialized",
        tier: Tier::Recommended,
        level: Level::Warning,
        cwe: "cwe-502",
        summary: "data taken from an HTTP request is passed to `unserialize`",
        kind: Kinds::DESERIALIZE,
        what: "a deserializer",
        across_only: true,
    },
    Spec {
        name: "request-value-logged",
        tier: Tier::Strict,
        level: Level::Warning,
        cwe: "cwe-117",
        summary: "a value taken from an HTTP request is written to a log as it is",
        kind: Kinds::LOG,
        what: "a log line",
        across_only: true,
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
            let rule = if s.across_only { rule.across_functions_only() } else { rule };
            Box::new(rule) as Box<dyn Rule>
        })
        .collect()
}
