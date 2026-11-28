use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::CATCH_CLAUSE;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{caught_types, names_type};
use crate::scope::Scopes;

/// `catch (NullPointerException e)` treats a programming error as an expected outcome: it
/// hides the real defect, a missing check for `null`, and catches every other
/// dereference of `null` in the block too.
pub(crate) struct CatchNullPointer(RuleInfo);

impl CatchNullPointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-null-pointer",
            Tier::Recommended,
            Level::Warning,
            &["smell", "cwe-395"],
            "a `NullPointerException` is caught instead of checking for `null`",
        ))
    }
}

impl Default for CatchNullPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchNullPointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CATCH_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            for ty in caught_types(clause) {
                if names_type(&scopes, ty, "java.lang.NullPointerException") {
                    cx.report(ty, "a `NullPointerException` is caught")
                        .note("check for `null` where it can occur instead")
                        .emit();
                }
            }
        }
    }
}
