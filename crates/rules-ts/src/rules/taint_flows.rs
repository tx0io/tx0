//! Input from HTTP requests that reaches a sink, across functions and files.
//!
//! Each rule is the taint analysis of `tx0-taint` for one kind of sink, with the models of
//! [`crate::taint`]. Input is the request of an Express, Next.js, Fastify or plain Node
//! handler, the context of a Koa middleware, parameters annotated with a request type of
//! the models and parameters that Nest fills from the request; it stays input through
//! string building, templates, objects and arrays, destructuring, callbacks, calls of
//! functions of the project, whose flow records the second phase composes, and calls of
//! libraries no model describes, if it was read from a part of the request. It stops being
//! input when it is converted to a number, escaped for the kind of sink, checked by a
//! function named for a check, compared with a constant, or found in a list.
//!
//! - `sql-query-from-request`: the text of an SQL query is built from input (CWE-89).
//!   Values passed apart from the text, as placeholders, are fine.
//! - `request-value-in-command`: a process is started with a command from input (CWE-78).
//! - `request-path-in-file-access`: a file is read, written or sent at a path from input
//!   (CWE-22). `path.basename` ends the flow.
//! - `request-url-fetched`: the server connects to an address from input (CWE-918). An
//!   address that starts with a constant scheme and host only chooses a path on it.
//! - `open-redirect`: a redirect goes to a location from input (CWE-601).
//! - `request-value-in-page`: input is sent as an HTML response without escaping (CWE-79).
//! - `xpath-from-request`: an `XPath` expression is built from input (CWE-643).
//! - `request-value-deserialized`: input is deserialized by a library that can rebuild
//!   functions (CWE-502).
//! - `request-value-evaluated`: input is run as code: `eval`, `new Function`, `vm`
//!   (CWE-94).
//! - `request-value-logged`: input is written to a log as it is, so a line break in it
//!   forges entries (CWE-117).

use tx0_config::{Level, Tier};
use tx0_rule::Rule;
use tx0_taint::{Kinds, TaintRule};

use super::info;
use crate::taint::JsResolve;

static RESOLVE: JsResolve = JsResolve;

fn rule(name: &str, tier: Tier, cwe: &str, summary: &str, kind: Kinds, what: &'static str) -> Box<dyn Rule> {
    Box::new(
        TaintRule::new(info(name, tier, Level::Warning, &["security", cwe], summary), kind, what, &RESOLVE)
            .through_unknown(),
    )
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
            Tier::Recommended,
            "cwe-94",
            "a value taken from an HTTP request is run as code or compiled as a template",
            Kinds::CODE,
            "code that is run",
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
