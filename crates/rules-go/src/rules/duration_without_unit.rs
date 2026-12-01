use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    BINARY_EXPR, CALL_EXPR, COMPOSITE_LIT, GT, GT_EQ, INT, KEYED_ELEMENT, LITERAL, LITERAL_VALUE, LT, LT_EQ,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, method_call, operator, unparen};

/// `context.WithTimeout(ctx, 30)`, `time.After(10)`, `http.Client{Timeout: 5}`: a
/// `time.Duration` counts nanoseconds, so a plain number gives a timeout of a few
/// nanoseconds, which has run out before the work starts. A unit was meant, as in
/// `30 * time.Second`.
///
/// The number must be an integer literal from 1 to 999, a duration shorter than a
/// microsecond that no one writes on purpose, given as the duration of `time.After`,
/// `time.Tick`, `time.NewTimer`, `time.NewTicker`, `time.AfterFunc`,
/// `context.WithTimeout` or `context.WithTimeoutCause`; added to, truncated or rounded
/// to `time.Now()`; compared with `time.Since(...)` or `time.Until(...)`; or set as a
/// timeout field of `http.Client`, `http.Server`, `http.Transport` or `net.Dialer`. The
/// functions and types are resolved through the imports. `time.Sleep` has a rule of its
/// own. Test files are left alone, where timers of a nanosecond test the scheduler.
pub(crate) struct DurationWithoutUnit(RuleInfo);

impl DurationWithoutUnit {
    pub(crate) fn new() -> Self {
        Self(info(
            "duration-without-unit",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a timeout or interval is given as a small number without a unit, which counts nanoseconds",
        ))
    }
}

impl Default for DurationWithoutUnit {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions that take a duration, with its position among their arguments.
const FUNCTIONS: [(&[u8], &[u8], usize); 7] = [
    (b"time", b"After", 0),
    (b"time", b"Tick", 0),
    (b"time", b"NewTimer", 0),
    (b"time", b"NewTicker", 0),
    (b"time", b"AfterFunc", 0),
    (b"context", b"WithTimeout", 1),
    (b"context", b"WithTimeoutCause", 1),
];

/// A type of a package, by import path and name, with its fields of type `time.Duration`.
type DurationFields = (&'static [u8], &'static [u8], &'static [&'static [u8]]);

/// The types with fields of type `time.Duration`, with those fields.
const FIELDS: [DurationFields; 4] = [
    (b"net/http", b"Client", &[b"Timeout"]),
    (b"net/http", b"Server", &[b"ReadTimeout", b"ReadHeaderTimeout", b"WriteTimeout", b"IdleTimeout"]),
    (
        b"net/http",
        b"Transport",
        &[b"TLSHandshakeTimeout", b"IdleConnTimeout", b"ResponseHeaderTimeout", b"ExpectContinueTimeout"],
    ),
    (b"net", b"Dialer", &[b"Timeout", b"KeepAlive", b"FallbackDelay"]),
];

impl Rule for DurationWithoutUnit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR, COMPOSITE_LIT]).imports(&["time", "context", "net/http", "net"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if cx.path().ends_with("_test.go") {
            return;
        }
        if ![&b"time"[..], b"context", b"net/http", b"net"].iter().any(|p| scope::imports(tree, p)) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found: Vec<(SyntaxNode<'_>, String)> = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            if let Some(f) = called(&scopes, call) {
                if let Some(&(_, name, at)) = FUNCTIONS.iter().find(|(p, n, _)| (*p, *n) == f)
                    && let Some(n) = arguments(call).get(at).copied().filter(|a| small(*a))
                {
                    found.push((n, format!("`{}` is given", String::from_utf8_lossy(name))));
                }
                continue;
            }
            let Some((receiver, method)) = method_call(call) else { continue };
            if !matches!(method, b"Add" | b"Truncate" | b"Round") {
                continue;
            }
            if called(&scopes, unparen(receiver)) != Some((b"time", b"Now")) {
                continue;
            }
            if let [n] = arguments(call).as_slice()
                && small(*n)
            {
                found.push((*n, format!("`{}` is given", String::from_utf8_lossy(method))));
            }
        }
        for compare in cx.nodes_of(BINARY_EXPR) {
            if !operator(compare).is_some_and(|o| [LT, LT_EQ, GT, GT_EQ].contains(&o)) {
                continue;
            }
            let sides: Vec<_> = compare.children().map(unparen).collect();
            let [left, right] = sides.as_slice() else { continue };
            let elapsed =
                |s: SyntaxNode<'_>| matches!(called(&scopes, s), Some((b"time", b"Since" | b"Until")));
            if elapsed(*left) && small(*right) {
                found.push((*right, "the elapsed time is compared with".to_owned()));
            } else if elapsed(*right) && small(*left) {
                found.push((*left, "the elapsed time is compared with".to_owned()));
            }
        }
        for literal in cx.nodes_of(COMPOSITE_LIT) {
            let Some(ty) = literal.first_child() else { continue };
            let Some(imported) = scopes.imported(ty) else { continue };
            let Some((_, _, fields)) = FIELDS.iter().find(|(p, t, _)| (*p, *t) == imported) else { continue };
            let Some(value) = literal.child(LITERAL_VALUE) else { continue };
            for element in value.children().filter(|e| e.kind() == KEYED_ELEMENT) {
                let mut parts = element.children();
                let (Some(key), Some(n)) = (parts.next(), parts.next()) else { continue };
                if fields.contains(&key.text()) && small(n) {
                    found.push((n, format!("`{}` is set to", String::from_utf8_lossy(key.text()))));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (n, what) in found {
            let text = cx.one_line(n);
            cx.report(n, format!("{what} `{text}`, which is {text} nanoseconds"))
                .note("a `time.Duration` counts nanoseconds; multiply by a unit such as `time.Second`")
                .emit();
        }
    }
}

/// Whether an expression is an integer literal from 1 to 999 in decimal.
fn small(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL
        && expr.first_token().is_some_and(|t| {
            let digits = t.text();
            t.kind() == INT
                && (1..=3).contains(&digits.len())
                && digits.iter().all(u8::is_ascii_digit)
                && digits[0] != b'0'
        })
}
