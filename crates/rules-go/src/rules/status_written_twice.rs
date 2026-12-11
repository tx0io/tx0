use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, EXPR_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::http::response_writer;
use crate::scope::{self, Scopes};
use crate::syntax::{method_call, statement_call, statements, unparen};

/// ```go
/// w.WriteHeader(http.StatusOK)
/// ...
/// w.WriteHeader(http.StatusInternalServerError)
/// ```
/// A response has one status line. The second `WriteHeader` changes nothing that the
/// client sees; `net/http` only logs a warning about a superfluous call, so the error the
/// handler meant to report reads as a success.
///
/// Reported is a `WriteHeader` statement on a parameter declared as `http.ResponseWriter`
/// that follows another one on the same writer in the same block.
pub(crate) struct StatusWrittenTwice(RuleInfo);

impl StatusWrittenTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "status-written-twice",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the status of a response is written a second time, which has no effect",
        ))
    }
}

impl Default for StatusWrittenTwice {
    fn default() -> Self {
        Self::new()
    }
}

fn writes_status<'a>(scopes: &Scopes<'_>, stmt: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    let call = statement_call(stmt)?;
    let (writer, b"WriteHeader") = method_call(call)? else { return None };
    // An informational status (1xx) goes out ahead of the final one.
    if crate::syntax::arguments(call)
        .first()
        .is_some_and(|s| super::header_set_after_write::informational(*s))
    {
        return None;
    }
    response_writer(scopes, writer).then_some(unparen(writer))
}

impl Rule for StatusWrittenTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") || !cx.text_has("WriteHeader") {
            return;
        }
        let scopes = Scopes::of(cx);
        for block in cx.nodes_of(BLOCK) {
            let mut written: Vec<&[u8]> = Vec::new();
            for stmt in statements(block) {
                let Some(writer) = writes_status(&scopes, stmt) else { continue };
                if written.contains(&writer.text()) {
                    cx.report(stmt, "the status was already written; this call has no effect").emit();
                } else {
                    written.push(writer.text());
                }
            }
        }
    }
}
