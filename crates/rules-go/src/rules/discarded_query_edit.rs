use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::EXPR_STMT;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope;
use crate::syntax::{arguments, method_call, statement_call, unparen};

/// `u.Query().Set("page", "2")`: `Query` of a `url.URL` parses the query string into a
/// new `url.Values` each time it is called, so setting, adding or deleting a value on the
/// result changes a copy that is dropped right away, and the URL keeps its old query.
/// The values are kept in a variable, changed, and written back with
/// `u.RawQuery = q.Encode()`.
///
/// Reported are expression statements that call `Set`, `Add` or `Del` directly on the
/// result of a method `Query` called without arguments, in a file that imports `net/url`
/// or `net/http`.
pub(crate) struct DiscardedQueryEdit(RuleInfo);

impl DiscardedQueryEdit {
    pub(crate) fn new() -> Self {
        Self(info(
            "discarded-query-edit",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the query of a URL is changed on a parsed copy that is then dropped",
        ))
    }
}

impl Default for DiscardedQueryEdit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DiscardedQueryEdit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT]).imports(&["net/url", "net/http"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"net/url") && !scope::imports(tree, b"net/http") {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = statement_call(stmt) else { continue };
            let Some((query, method @ (b"Set" | b"Add" | b"Del"))) = method_call(call) else { continue };
            let query = unparen(query);
            if !matches!(method_call(query), Some((_, b"Query"))) || !arguments(query).is_empty() {
                continue;
            }
            let method = String::from_utf8_lossy(method);
            let shown = cx.text_of(query).to_owned();
            cx.report(call, format!("`{method}` changes a copy made by `{shown}`, which is dropped"))
                .note("keep the values in a variable, change them, and assign `RawQuery = q.Encode()`")
                .emit();
        }
    }
}
