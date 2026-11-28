use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BLOCK, CATCH_CLAUSE, NAMED_TYPE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::has_comment;

/// `catch (Exception $e) {}`: an empty catch swallows the error, and the program goes on
/// in a state nobody checked. A comment in the block that says why the error does not
/// matter is enough to leave it alone.
pub(crate) struct EmptyCatch(RuleInfo);

impl EmptyCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-catch",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a catch block is empty and says nothing about why",
        ))
    }
}

impl Rule for EmptyCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(CATCH_CLAUSE)
            .filter_map(|c| {
                c.child(BLOCK).filter(|b| b.first_child().is_none() && !has_comment(*b)).map(|b| (c, b))
            })
            .collect();
        for (clause, block) in found {
            let class = clause
                .child(NAMED_TYPE)
                .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                .unwrap_or_default();
            cx.report(block, format!("this catch of `{class}` swallows the error"))
                .note("handle or log the error, or say in a comment why it can be ignored")
                .emit();
        }
    }
}
