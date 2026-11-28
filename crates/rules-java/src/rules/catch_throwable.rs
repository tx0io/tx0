use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, CATCH_CLAUSE, THROW_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{caught_types, names_type};
use crate::scope::Scopes;
use crate::syntax::one_line;

/// `catch (Throwable t)` and `catch (Error e)` also catch what a program cannot recover
/// from, such as `OutOfMemoryError` and `StackOverflowError`, and failed assertions of
/// tests. The program then carries on in a state nobody planned for.
///
/// A clause whose block throws, as code that cleans up and rethrows does, is left alone.
pub(crate) struct CatchThrowable(RuleInfo);

impl CatchThrowable {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-throwable",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a handler for every throwable, or for fatal errors, lets the program go on after them",
        ))
    }
}

impl Default for CatchThrowable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchThrowable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CATCH_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(block) = clause.child(BLOCK) else { continue };
            if block.descendants().any(|n| n.kind() == THROW_STMT) {
                continue;
            }
            for ty in caught_types(clause) {
                if names_type(&scopes, ty, "java.lang.Throwable")
                    || names_type(&scopes, ty, "java.lang.Error")
                {
                    let name = one_line(cx, ty);
                    cx.report(
                        ty,
                        format!("catching `{name}` also catches errors the program cannot recover from"),
                    )
                    .note("catch the exceptions the block is expected to throw")
                    .emit();
                }
            }
        }
    }
}
