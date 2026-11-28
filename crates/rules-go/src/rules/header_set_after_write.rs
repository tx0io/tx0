use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, CALL_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::http::response_writer;
use crate::scope::{self, Scopes};
use crate::syntax::{method_call, statement_call, statements, unparen};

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
/// `http.ResponseWriter`.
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
    let (writer, b"WriteHeader" | b"Write") = method_call(call)? else { return None };
    response_writer(scopes, writer).then_some(writer)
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
            for stmt in statements(block) {
                if let Some(writer) = writes(&scopes, stmt) {
                    written.push(writer);
                    continue;
                }
                let Some((writer, call)) = sets_header(stmt) else { continue };
                if written.iter().any(|w| w.text() == unparen(writer).text()) {
                    cx.report(call, "the header is set after the response was started and is not sent")
                        .note("set headers before `WriteHeader` and `Write`")
                        .emit();
                }
            }
        }
    }
}
