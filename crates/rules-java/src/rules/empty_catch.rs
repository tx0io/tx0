use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, CATCH_CLAUSE, PARAM};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{caught_types, has_comment, name, simple_name};

/// `catch (IOException e) {}` hides the failure: the program goes on as if the call had
/// worked, and nobody learns why it later misbehaves.
///
/// A block with a comment says why the exception does not matter and is left alone, as is
/// a parameter named `ignored`, `ignore`, `expected`, `unused` or `_`, and a clause for
/// `InterruptedException`, which another rule covers.
pub(crate) struct EmptyCatch(RuleInfo);

impl EmptyCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-catch",
            Tier::Recommended,
            Level::Warning,
            &["smell", "cwe-390"],
            "an exception is caught and ignored without a comment",
        ))
    }
}

impl Default for EmptyCatch {
    fn default() -> Self {
        Self::new()
    }
}

const DELIBERATE: [&[u8]; 6] = [b"ignored", b"ignore", b"expected", b"unused", b"_", b"ignoredException"];

impl Rule for EmptyCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CATCH_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(block) = clause.child(BLOCK) else { continue };
            if block.children().next().is_some() || has_comment(block) {
                continue;
            }
            let Some(param) = clause.child(PARAM) else { continue };
            if name(param).is_some_and(|n| DELIBERATE.contains(&n)) {
                continue;
            }
            let types = caught_types(clause);
            if types.iter().any(|t| simple_name(*t) == Some(b"InterruptedException")) {
                continue;
            }
            cx.report(block, "the exception is caught and ignored")
                .note("handle it, or say in a comment why it can be ignored")
                .emit();
        }
    }
}
