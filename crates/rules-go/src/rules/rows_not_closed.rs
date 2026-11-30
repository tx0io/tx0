use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::resource::{Names, acquisitions, uses};
use crate::scope::{self, Scopes};
use crate::syntax::method_call;

/// `rows, err := db.Query(q)` in a function that never calls `rows.Close()`: the rows keep
/// their connection busy until every row has been read, so a loop that stops early, or an
/// error on the way, leaves the connection taken, and the pool runs dry.
///
/// The file must import `database/sql`, and the call must be a method `Query` or
/// `QueryContext` whose two results go to a local variable and one more target. The
/// function must not call `Close` on the variable, and the variable must not leave the
/// function: rows that are returned, stored or passed to another function may be closed
/// elsewhere.
pub(crate) struct RowsNotClosed(RuleInfo);

impl RowsNotClosed {
    pub(crate) fn new() -> Self {
        Self(info(
            "rows-not-closed",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources"],
            "the rows of a database query are never closed, which holds on to the connection",
        ))
    }
}

impl Default for RowsNotClosed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RowsNotClosed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.imports(&["database/sql"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"database/sql") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut names = Names::default();
        for acquired in acquisitions(cx, &scopes) {
            let Some((_, method @ (b"Query" | b"QueryContext"))) = method_call(acquired.call) else {
                continue;
            };
            if acquired.targets != 2 {
                continue;
            }
            let uses = uses(&scopes, &mut names, acquired.function, acquired.target);
            if uses.escapes || uses.methods.contains(&&b"Close"[..]) {
                continue;
            }
            let name = String::from_utf8_lossy(acquired.name.text()).into_owned();
            let method = String::from_utf8_lossy(method);
            cx.report(acquired.call, format!("the rows `{name}` from `{method}` are never closed"))
                .note(format!("close them with `defer {name}.Close()` after the error check"))
                .emit();
        }
    }
}
