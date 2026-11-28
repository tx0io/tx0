use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CATCH_CLAUSE, CATCH_DECL, NAME, OBJECT_CREATION, THROW_EXPR, THROW_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::{in_catch, mentions, report_token};

use super::info;

/// Wrapping an exception in a more meaningful one is good practice, but the wrapper should
/// carry the original as its `InnerException`: without it, the stack trace and message of the
/// actual failure are lost, and the log shows only where it was translated. The rule reports
/// `throw new ...` inside a `catch` that names the caught exception, when the new
/// exception's arguments do not mention it.
pub(crate) struct CauseDroppedInCatch(RuleInfo);

impl CauseDroppedInCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "cause-dropped-in-catch",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `catch` throws a new exception without passing the caught one as its inner exception",
        ))
    }
}

impl Default for CauseDroppedInCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CauseDroppedInCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["catch"]) {
            return;
        }
        for kind in [THROW_STMT, THROW_EXPR] {
            for throw in cx.nodes_of(kind) {
                let Some(created) = throw.first_child().filter(|c| c.kind() == OBJECT_CREATION) else {
                    continue;
                };
                let Some(catch) = in_catch(throw) else { continue };
                debug_assert_eq!(catch.kind(), CATCH_CLAUSE);
                let Some(name) = catch.child(CATCH_DECL).and_then(|d| d.child(NAME)) else { continue };
                if mentions(created, name.text()) {
                    continue;
                }
                let shown = String::from_utf8_lossy(name.text()).into_owned();
                let Some(keyword) = throw.first_token() else { continue };
                report_token(
                    cx,
                    keyword,
                    throw,
                    format!("the new exception does not keep `{shown}` as its cause"),
                )
                .note("pass the caught exception as the inner exception")
                .emit();
            }
        }
    }
}
