use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{BLOCK, CATCH_CLAUSE, DECLARATOR, NAME, NAME_REF, THROW_STMT};

use super::info;
use crate::syntax::{recovered, statements, unparen};

/// `catch (e) { throw e; }`: a `catch` clause that only throws the error it caught again
/// changes nothing, since the error would have left the `try` statement anyway. It reads as
/// if errors were handled when they are not.
///
/// Only a clause whose single statement throws its own parameter, unchanged, is reported.
pub(crate) struct UselessCatch(RuleInfo);

impl UselessCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "useless-catch",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `catch` clause only throws the error it caught again",
        ))
    }
}

impl Default for UselessCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UselessCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CATCH_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(param) = clause
                .child(DECLARATOR)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .filter(|n| n.kind() == NAME)
            else {
                continue;
            };
            let Some(block) = clause.child(BLOCK) else { continue };
            let mut body = statements(block);
            let (Some(only), None) = (body.next(), body.next()) else { continue };
            let rethrows = only.kind() == THROW_STMT
                && only
                    .first_child()
                    .map(unparen)
                    .is_some_and(|e| e.kind() == NAME_REF && e.text() == param.text());
            if !rethrows || recovered(clause) {
                continue;
            }
            let name = String::from_utf8_lossy(param.text()).into_owned();
            cx.report(only, format!("this `catch` only throws `{name}` again"))
                .note("remove the clause, or the whole `try` if nothing else is left")
                .emit();
        }
    }
}
