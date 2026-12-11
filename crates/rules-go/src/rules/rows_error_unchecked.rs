use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, FOR_STMT, IDENT, SELECTOR_EXPR};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use crate::resource::{Names, acquisitions, uses};
use crate::scope::{self, Scopes};
use crate::sql::{Handles, PACKAGE};
use crate::syntax::{called, method_call};

/// `for rows.Next() { ... }` without `rows.Err()` afterwards: `Next` returns false both
/// when the rows are done and when reading them failed, so without asking `Err` a failure
/// in the middle looks like a complete result. `bufio.Scanner` works the same way with
/// `Scan` and `Err`.
///
/// The variable must be local and hold the first result of a method `Query` or
/// `QueryContext` with two results in a file that imports `database/sql`, or on a field or
/// variable that another file of the package declares with a type of `database/sql`, as
/// `d.db` for a field `db *sql.DB`, or the result of
/// `bufio.NewScanner`. The function must call `Next` or `Scan` on it inside a `for` loop,
/// never `Err`, and the variable must not leave the function, where someone else could
/// check the error. A single `Scan` that reads the first line loops over nothing.
pub(crate) struct RowsErrorUnchecked(RuleInfo);

impl RowsErrorUnchecked {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "rows-error-unchecked",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "rows of a database query or lines of a scanner are read in a loop whose ending error is never checked",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for RowsErrorUnchecked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RowsErrorUnchecked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(PACKAGE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        let handles = Handles::of(cx);
        if !handles.any() && !scope::imports(cx.tree(), b"bufio") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut names = Names::default();
        for acquired in acquisitions(cx, &scopes) {
            let rows = acquired.targets == 2
                && matches!(method_call(acquired.call),
                    Some((receiver, b"Query" | b"QueryContext")) if handles.receives(&scopes, receiver));
            let scanner = called(&scopes, acquired.call) == Some((b"bufio", b"NewScanner"));
            if !rows && !scanner {
                continue;
            }
            let step: &[u8] = if rows { b"Next" } else { b"Scan" };
            let uses = uses(&scopes, &mut names, acquired.function, acquired.target);
            if uses.escapes || !uses.methods.contains(&step) || uses.methods.contains(&&b"Err"[..]) {
                continue;
            }
            // `if s.Scan() { first := s.Text() }` reads one line and loops over nothing.
            let looped = names.of(&scopes, acquired.function, acquired.target).into_iter().any(|name| {
                let step_call = name.parent().filter(|p| p.kind() == SELECTOR_EXPR).is_some_and(|p| {
                    p.child_token(IDENT).is_some_and(|m| m.text() == step)
                        && p.parent().is_some_and(|c| c.kind() == CALL_EXPR && c.first_child() == Some(p))
                });
                step_call
                    && name
                        .ancestors()
                        .take_while(|a| *a != acquired.function)
                        .any(|a| a.kind() == FOR_STMT)
            });
            if !looped {
                continue;
            }
            let name = String::from_utf8_lossy(acquired.name.text()).into_owned();
            let step = String::from_utf8_lossy(step);
            cx.report(
                acquired.name,
                format!("`{name}.{step}` is looped over but `{name}.Err()` is never checked"),
            )
            .note(format!("`{step}` also returns false when reading fails; `Err` tells the two apart"))
            .emit();
        }
    }
}
