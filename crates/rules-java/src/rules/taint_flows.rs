//! Input from HTTP requests that reaches a sink, across methods and files.
//!
//! Each rule is the taint analysis of `tx0-taint` for one kind of sink, with the models of
//! [`crate::taint`]. Input is what a servlet request carries and what Spring and JAX-RS
//! bind to parameters from the request, with an annotation such as `@RequestParam` or, in a
//! handler method, without one; it stays input through string building,
//! formatting, collections, getters and calls of methods of the project, whose flow
//! records the second phase of a check composes. It stops being input when it is
//! converted to a number or a date, escaped for the kind of sink, checked with a guard such
//! as `startsWith` or `matches`, or compared with a constant. Values that pass through
//! calls that neither a model nor the project describes are not followed, so a finding
//! has a complete trace: where the input enters, each call it passes, and the sink.
//!
//! - `sql-query-from-request`: SQL or JPQL text is built from input (CWE-89). Values bound
//!   to a prepared statement are not text of the query and are fine.
//! - `request-value-in-command`: a process is started with a command from input
//!   (CWE-78).
//! - `request-path-in-file-access`: a file is opened, written or resolved at a path from
//!   input (CWE-22). `getFileName`, `FilenameUtils.getName` and a `startsWith` check of
//!   the normalized path end the flow.
//! - `request-url-fetched`: the server connects to an address from input (CWE-918). An
//!   address that starts with a constant scheme and host only chooses a path on it.
//! - `open-redirect`: a redirect goes to a location from input (CWE-601), through
//!   `sendRedirect`, a `RedirectView`, a returned `"redirect:" + ...` or the JAX-RS
//!   `Response.seeOther` and `Response.temporaryRedirect`.
//! - `request-value-in-page`: input is written to the response writer of a servlet
//!   without HTML escaping (CWE-79).
//! - `ldap-filter-from-request`: an LDAP search filter contains input that no LDAP
//!   encoder escaped (CWE-90).
//! - `xpath-from-request`: an `XPath` expression is built from input (CWE-643).
//! - `request-value-deserialized`: input is deserialized into objects of classes it
//!   chooses: `ObjectInputStream`, `XMLDecoder`, `XStream`, the `load` of `SnakeYAML` (CWE-502).
//! - `request-value-evaluated`: input is run as code (CWE-94, CWE-917): parsed as an
//!   expression of `SpEL`, Jakarta EL, OGNL, MVEL or JEXL, evaluated by Groovy or a script
//!   engine, or as a Velocity template.
//! - `request-value-in-header`: a response header is set from input that may hold line
//!   breaks (CWE-113).
//! - `request-value-logged`: input is written to a log as it is, so a line break in it
//!   forges entries (CWE-117).

use tx0_config::{Level, Tier};
use tx0_rule::Rule;
use tx0_taint::{Kinds, TaintRule};

use super::info;
use crate::taint::JavaResolve;

static RESOLVE: JavaResolve = JavaResolve;

fn rule(name: &str, tier: Tier, cwe: &str, summary: &str, kind: Kinds, what: &'static str) -> Box<dyn Rule> {
    Box::new(TaintRule::new(
        info(name, tier, Level::Warning, &["security", cwe], summary),
        kind,
        what,
        &RESOLVE,
    ))
}

pub(super) fn rules() -> Vec<Box<dyn Rule>> {
    vec![
        rule(
            "sql-query-from-request",
            Tier::Recommended,
            "cwe-89",
            "the text of an SQL query is built from a value taken from an HTTP request",
            Kinds::SQL,
            "the text of an SQL query",
        ),
        rule(
            "request-value-in-command",
            Tier::Recommended,
            "cwe-78",
            "a process is started with a command taken from an HTTP request",
            Kinds::COMMAND,
            "a command",
        ),
        rule(
            "request-path-in-file-access",
            Tier::Recommended,
            "cwe-22",
            "a file is opened, written or resolved at a path taken from an HTTP request without a check",
            Kinds::PATH,
            "a file path",
        ),
        rule(
            "request-url-fetched",
            Tier::Recommended,
            "cwe-918",
            "a server connects to an address taken from an incoming request without a check",
            Kinds::URL,
            "the address of an outgoing connection",
        ),
        rule(
            "open-redirect",
            Tier::Recommended,
            "cwe-601",
            "a handler redirects to a location taken from the request without a check",
            Kinds::REDIRECT,
            "a redirect target",
        ),
        rule(
            "request-value-in-page",
            Tier::Recommended,
            "cwe-79",
            "a value taken from an HTTP request is written into an HTML response without escaping",
            Kinds::HTML,
            "an HTML response",
        ),
        rule(
            "ldap-filter-from-request",
            Tier::Recommended,
            "cwe-90",
            "an LDAP search filter contains a value taken from an HTTP request without escaping",
            Kinds::LDAP,
            "an LDAP filter",
        ),
        rule(
            "xpath-from-request",
            Tier::Recommended,
            "cwe-643",
            "an XPath expression is built from a value taken from an HTTP request",
            Kinds::XPATH,
            "an XPath expression",
        ),
        rule(
            "request-value-deserialized",
            Tier::Recommended,
            "cwe-502",
            "data taken from an HTTP request is deserialized into objects of classes it names",
            Kinds::DESERIALIZE,
            "a deserializer",
        ),
        rule(
            "request-value-evaluated",
            Tier::Strict,
            "cwe-94",
            "a value taken from an HTTP request is run as code: an expression, a script or a template",
            Kinds::CODE,
            "code that is run",
        ),
        rule(
            "request-value-in-header",
            Tier::Strict,
            "cwe-113",
            "a response header is set from a value taken from an HTTP request",
            Kinds::HEADER,
            "a response header",
        ),
        rule(
            "request-value-logged",
            Tier::Strict,
            "cwe-117",
            "a value taken from an HTTP request is written to a log as it is",
            Kinds::LOG,
            "a log line",
        ),
    ]
}
