use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::resource::{Names, acquisitions, uses};
use crate::scope::{self, Scopes};
use crate::syntax::method_call;

/// `tx, err := db.Begin()` in a function that calls `tx.Commit()` but never
/// `tx.Rollback()`: every return between the two, usually on an error, leaves the
/// transaction open, holding its connection and its locks until the database gives up on
/// it. The usual pattern is `defer tx.Rollback()` right after the error check, which does
/// nothing once `Commit` has succeeded.
///
/// The file must import `database/sql`, and the call must be a method `Begin` or `BeginTx`
/// whose two results go to a local variable and one more target. The function must not
/// call `Rollback` on the variable, and the variable must not leave the function.
pub(crate) struct TransactionNotRolledBack(RuleInfo);

impl TransactionNotRolledBack {
    pub(crate) fn new() -> Self {
        Self(info(
            "transaction-not-rolled-back",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources"],
            "a database transaction is started in a function that never rolls it back",
        ))
    }
}

impl Default for TransactionNotRolledBack {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TransactionNotRolledBack {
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
            let Some((_, b"Begin" | b"BeginTx")) = method_call(acquired.call) else { continue };
            if acquired.targets != 2 {
                continue;
            }
            let uses = uses(&scopes, &mut names, acquired.function, acquired.target);
            if uses.escapes || uses.methods.contains(&&b"Rollback"[..]) {
                continue;
            }
            let name = String::from_utf8_lossy(acquired.name.text()).into_owned();
            cx.report(acquired.call, format!("the transaction `{name}` is never rolled back"))
                .note(format!("`defer {name}.Rollback()` after the error check ends it on every path; it does nothing after a commit"))
                .emit();
        }
    }
}
