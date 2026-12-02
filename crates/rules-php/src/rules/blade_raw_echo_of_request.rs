#![allow(clippy::wildcard_imports)]

use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, method_name, plain_name, unparen, variable_name};

rule! {
    /// `{!! request('q') !!}` in a Blade template: `{!! !!}` prints its value without
    /// escaping, so what the request sent goes into the page as HTML, and a link with a
    /// script in the query runs that script in the browser of whoever opens it. Print
    /// request values with `{{ }}`, which escapes them.
    ///
    /// Reported in `.blade.php` files: a `{!! !!}` whose value is a read of the request,
    /// as written or through concatenation, `??`, the conditional operator and functions
    /// that pass text on such as `nl2br`: `request('q')`, `request()->input('q')`,
    /// `$request->q`, `Request::input('q')`, `old('q')` or a superglobal. Input given to
    /// other calls (components, `json_encode`, `e`) is left alone, and so are variables a
    /// controller passes to the view.
    BladeRawEchoOfRequest,
    "blade-raw-echo-of-request",
    Strict,
    Error,
    ["security", "cwe-79"],
    "a Blade template prints request input with `{!! !!}`, without escaping",
}

/// Whether a `{!! !!}` expression is request input, as written or after functions that
/// pass text on: `request('q')`, `$request->input('q') ?? ''`, `'Hi ' . old('name')`,
/// `nl2br(request('bio'))`. Input given to other calls, such as a component or
/// `json_encode`, is left alone: those build or escape their output.
fn prints_input(expression: &str) -> bool {
    let source = format!("<?php echo {expression};");
    let tree = tx0_php::parse(source.as_bytes());
    if !tree.errors().is_empty() {
        return false;
    }
    let Some(echo) = tree.root().descendants().find(|n| n.kind() == ECHO_STMT) else { return false };
    let mut stack: Vec<SyntaxNode<'_>> = echo.children().collect();
    let mut steps = 0;
    while let Some(node) = stack.pop() {
        steps += 1;
        if steps > 500 {
            return false;
        }
        let node = unparen(node);
        if reads_request(node) {
            return true;
        }
        match node.kind() {
            BINARY_EXPR
                if node.child_tokens().next().is_some_and(|t| matches!(t.kind(), DOT | QUESTION2)) =>
            {
                stack.extend(node.children());
            }
            CONDITIONAL_EXPR => stack.extend(node.children().skip(1)),
            INTERPOLATED_STRING | HEREDOC => {
                stack.extend(
                    node.children()
                        .filter_map(|p| if p.kind() == INTERPOLATION { p.first_child() } else { Some(p) }),
                );
            }
            CALL_EXPR if Call::of(node).is_some_and(|c| PASSING.contains(&c.name())) => {
                stack.extend(node.child(ARG_LIST).into_iter().flat_map(SyntaxNode::children));
            }
            _ => {}
        }
    }
    false
}

/// The functions that pass text on unescaped.
const PASSING: [&str; 12] = [
    "trim",
    "ltrim",
    "rtrim",
    "strtolower",
    "strtoupper",
    "ucfirst",
    "ucwords",
    "nl2br",
    "str_replace",
    "urldecode",
    "html_entity_decode",
    "strval",
];

/// Whether a node reads a value of the request: `request('q')`, `request()->input('q')`,
/// `request()->q`, `$request->q`, `Request::input('q')`, `old('q')` or a superglobal.
fn reads_request(node: SyntaxNode<'_>) -> bool {
    let request_object = |n: SyntaxNode<'_>| {
        Call::of(n).is_some_and(|c| c.name() == "request" && c.arg_count() == 0)
            || variable_name(n) == Some("request")
    };
    match node.kind() {
        CALL_EXPR => {
            Call::of(node).is_some_and(|c| matches!(c.name(), "request" | "old") && c.arg_count() > 0)
        }
        METHOD_CALL => {
            method_name(node).is_some_and(|m| {
                matches!(
                    m.as_str(),
                    "input"
                        | "query"
                        | "get"
                        | "post"
                        | "cookie"
                        | "header"
                        | "string"
                        | "str"
                        | "fullurl"
                        | "url"
                )
            }) && node.first_child().is_some_and(request_object)
        }
        PROPERTY_FETCH => {
            node.children().nth(1).is_none()
                && node.first_child().is_some_and(request_object)
                && node.child_tokens().filter(|t| t.kind() == IDENT).last().is_some_and(|t| {
                    !matches!(
                        t.text(),
                        b"attributes"
                            | b"request"
                            | b"query"
                            | b"server"
                            | b"files"
                            | b"cookies"
                            | b"headers"
                    )
                })
        }
        STATIC_CALL => {
            node.first_child()
                .and_then(plain_name)
                .is_some_and(|n| n == "request" || n.ends_with("\\facades\\request"))
                && method_name(node).is_some_and(|m| {
                    matches!(m.as_str(), "input" | "query" | "get" | "post" | "cookie" | "header")
                })
        }
        INDEX_EXPR => node
            .first_child()
            .and_then(variable_name)
            .is_some_and(|v| matches!(v, "_GET" | "_POST" | "_REQUEST" | "_COOKIE")),
        _ => false,
    }
}

fn check(cx: &mut Context<'_>) {
    if !cx.path().ends_with(".blade.php") || !cx.text_has("{!!") {
        return;
    }
    let mut found = Vec::new();
    for stmt in cx.nodes_of(INLINE_HTML_STMT) {
        for token in stmt.child_tokens().filter(|t| t.kind() == INLINE_HTML) {
            let text = token.text();
            let start = token.text_range().start;
            let mut at = 0;
            while let Some(open) = find(&text[at..], b"{!!") {
                let begin = at + open;
                let Some(close) = find(&text[begin + 3..], b"!!}") else { break };
                let end = begin + 3 + close + 3;
                let inner = String::from_utf8_lossy(&text[begin + 3..end - 3]);
                if prints_input(&inner) {
                    found.push((
                        stmt,
                        start + u32::try_from(begin).unwrap_or(0),
                        start + u32::try_from(end).unwrap_or(0),
                    ));
                }
                at = end;
            }
        }
    }
    for (stmt, from, to) in found {
        cx.report_span(
            tx0_diagnostics::Span::new(from, to),
            crate::symbol(stmt),
            "request input is printed without escaping",
        )
        .note("print it with `{{ }}`, which escapes it")
        .emit();
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}
