use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};

use super::info;
use crate::resource::{Names, acquisitions, uses};
use crate::scope::Scopes;
use crate::sql::{Handles, PACKAGE};
use crate::syntax::method_call;

/// `rows, err := db.Query(q)` in a function that never calls `rows.Close()`: the rows keep
/// their connection busy until every row has been read, so a loop that stops early, or an
/// error on the way, leaves the connection taken, and the pool runs dry.
///
/// The file must import `database/sql`, or the call be on a field or variable that another
/// file of the package declares with a type of `database/sql`, as `d.db` for a field
/// `db *sql.DB`. The call must be a method `Query` or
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
        Triggers::ALWAYS.tokens(&["Query", "QueryContext"])
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(PACKAGE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        let handles = Handles::of(cx);
        if !handles.any() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut names = Names::default();
        for acquired in acquisitions(cx, &scopes) {
            let Some((receiver, method @ (b"Query" | b"QueryContext"))) = method_call(acquired.call) else {
                continue;
            };
            if acquired.targets != 2 || !handles.receives(&scopes, receiver) {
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
