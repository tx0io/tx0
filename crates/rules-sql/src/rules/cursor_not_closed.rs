use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CLOSE_STMT, NAME_REF, OPEN_STMT};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::flow::{own_nodes, routine_of};
use crate::syntax::{is_name_token, normalize};

/// A cursor opened in a routine and never closed there stays open until the session ends
/// or, in T-SQL with a global cursor, keeps its name taken, so a second call fails with
/// "cursor already exists". Cursors returned to the caller through a parameter are left
/// alone.
pub(crate) struct CursorNotClosed(RuleInfo);

impl CursorNotClosed {
    pub(crate) fn new() -> Self {
        Self(info(
            "cursor-not-closed",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a cursor is opened in a routine that never closes it",
        ))
    }
}

impl Default for CursorNotClosed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CursorNotClosed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for open in cx.nodes_of(OPEN_STMT) {
            let Some(name) = open
                .child(NAME_REF)
                .and_then(tx0_syntax::SyntaxNode::first_token)
                .filter(|t| is_name_token(*t))
            else {
                continue;
            };
            // Cursor variables opened `FOR` a query are usually returned or handed on.
            let scopes = crate::scope::Scopes::of(cx);
            if scopes.resolve(name).is_none_or(|d| d.kind != crate::scope::DeclKind::Cursor) {
                continue;
            }
            let name = normalize(name.text());
            let Some(routine) = routine_of(open) else { continue };
            let closed = own_nodes(routine).into_iter().any(|n| n.kind() == CLOSE_STMT && closes(n, &name));
            let returned = routine.descendants().any(|n| {
                n.kind() == tx0_sql::kind::PARAM
                    && n.first_token().is_some_and(|t| normalize(t.text()) == name)
            });
            if !closed && !returned {
                super::report(cx, open, format!("the cursor `{name}` is never closed in this routine"))
                    .emit();
            }
        }
    }
}

fn closes(close: SyntaxNode<'_>, name: &str) -> bool {
    close.child_tokens().any(|t| is_name_token(t) && normalize(t.text()) == name)
}
