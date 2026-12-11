use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, CALL_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::http::response_writer;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, int_value, method_call, statement_call, statements, string_value, unparen};

/// ```go
/// w.WriteHeader(http.StatusCreated)
/// w.Header().Set("Location", url)
/// ```
/// The headers of a response go out with its status line, when `WriteHeader` or the first
/// `Write` is called; a header set after that is dropped without an error. The headers
/// are set first.
///
/// Reported is a `Set`, `Add` or `Del` on `w.Header()` that follows, in the same block, a
/// statement that calls `WriteHeader` or `Write` on the same parameter declared as
/// `http.ResponseWriter`. An informational status (`WriteHeader(http.StatusEarlyHints)`)
/// does not start the response, and a trailer, announced in the `Trailer` header or named
/// with `http.TrailerPrefix`, is meant to be set after the body.
pub(crate) struct HeaderSetAfterWrite(RuleInfo);

impl HeaderSetAfterWrite {
    pub(crate) fn new() -> Self {
        Self(info(
            "header-set-after-write",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a response header is set after the status or body was written, so it is never sent",
        ))
    }
}

impl Default for HeaderSetAfterWrite {
    fn default() -> Self {
        Self::new()
    }
}

/// The writer that a statement writes the status or body to.
fn writes<'a>(scopes: &Scopes<'_>, stmt: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let call = statement_call(stmt)?;
    if stmt.kind() != tx0_go::kind::EXPR_STMT {
        return None;
    }
    let (writer, method) = method_call(call)?;
    match method {
        b"Write" => {}
        b"WriteHeader" if !arguments(call).first().is_some_and(|s| informational(*s)) => {}
        _ => return None,
    }
    response_writer(scopes, writer).then_some(writer)
}

/// Whether a status is informational (1xx), which is sent ahead of the response.
pub(super) fn informational(status: SyntaxNode<'_>) -> bool {
    if let Some(code) = int_value(status) {
        return (100..200).contains(&code);
    }
    let text = unparen(status).text();
    [&b"StatusContinue"[..], b"StatusSwitchingProtocols", b"StatusProcessing", b"StatusEarlyHints"]
        .iter()
        .any(|name| {
            text.ends_with(name) && (text.len() == name.len() || text[text.len() - name.len() - 1] == b'.')
        })
}

/// The name a header call is given, as a string literal: its first argument.
fn header_name(call: SyntaxNode<'_>) -> Option<Vec<u8>> {
    let first = unparen(*arguments(call).first()?);
    string_value(first.text())
}

/// Whether a header call sets a trailer: its name is `http.TrailerPrefix + ...` or starts
/// with `Trailer:`, or the `Trailer` header announced it before.
fn is_trailer(call: SyntaxNode<'_>, announced: &[Vec<u8>]) -> bool {
    let Some(first) = arguments(call).first().map(|a| unparen(*a)) else { return false };
    if first.text().windows(b"TrailerPrefix".len()).any(|w| w == b"TrailerPrefix") {
        return true;
    }
    header_name(call).is_some_and(|name| {
        (name.len() >= 8 && name[..8].eq_ignore_ascii_case(b"Trailer:"))
            || announced.iter().any(|a| a.eq_ignore_ascii_case(&name))
    })
}

/// The names a call `Set("Trailer", "A, B")` or `Add("Trailer", "A")` announces.
fn announces(call: SyntaxNode<'_>) -> Vec<Vec<u8>> {
    if !header_name(call).is_some_and(|n| n.eq_ignore_ascii_case(b"Trailer")) {
        return Vec::new();
    }
    let Some(value) = arguments(call).get(1).and_then(|v| string_value(unparen(*v).text())) else {
        return Vec::new();
    };
    value.split(|&b| b == b',').map(|n| n.trim_ascii().to_vec()).filter(|n| !n.is_empty()).collect()
}

/// The writer whose headers a statement changes, with the call.
fn sets_header(stmt: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, SyntaxNode<'_>)> {
    let call = statement_call(stmt)?;
    let (header, b"Set" | b"Add" | b"Del") = method_call(call)? else { return None };
    let header = unparen(header);
    if header.kind() != CALL_EXPR {
        return None;
    }
    let (writer, b"Header") = method_call(header)? else { return None };
    Some((writer, call))
}

impl Rule for HeaderSetAfterWrite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !scope::imports(cx.tree(), b"net/http")
            || !(text.contains("WriteHeader") || text.contains(".Write("))
        {
            return;
        }
        let scopes = Scopes::of(cx);
        for block in cx.nodes_of(BLOCK) {
            let mut written: Vec<SyntaxNode<'_>> = Vec::new();
            let mut trailers: Vec<Vec<u8>> = Vec::new();
            for stmt in statements(block) {
                if let Some(writer) = writes(&scopes, stmt) {
                    written.push(writer);
                    continue;
                }
                let Some((writer, call)) = sets_header(stmt) else { continue };
                trailers.extend(announces(call));
                if written.iter().any(|w| w.text() == unparen(writer).text()) && !is_trailer(call, &trailers)
                {
                    cx.report(call, "the header is set after the response was started and is not sent")
                        .note("set headers before `WriteHeader` and `Write`")
                        .emit();
                }
            }
        }
    }
}
