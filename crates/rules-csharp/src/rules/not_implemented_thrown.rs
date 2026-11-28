use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{OBJECT_CREATION, THROW_EXPR, THROW_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::report_token;
use crate::types::{type_child, type_text};

use super::info;

/// Generated stubs throw `NotImplementedException` until someone fills them in; one that
/// remains in shipped code fails at run time on a path the compiler cannot see. Where the
/// operation is deliberately not offered, `NotSupportedException` says so.
pub(crate) struct NotImplementedThrown(RuleInfo);

impl NotImplementedThrown {
    pub(crate) fn new() -> Self {
        Self(info(
            "not-implemented-thrown",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "`NotImplementedException` is thrown, which marks code that was never written",
        ))
    }
}

impl Default for NotImplementedThrown {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NotImplementedThrown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["NotImplemented"]) {
            return;
        }
        for kind in [THROW_STMT, THROW_EXPR] {
            for throw in cx.nodes_of(kind) {
                let Some(created) = throw.first_child().filter(|c| c.kind() == OBJECT_CREATION) else {
                    continue;
                };
                if type_child(created)
                    .map(type_text)
                    .is_some_and(|t| t == "NotImplementedException" || t == "System.NotImplementedException")
                {
                    let Some(keyword) = throw.first_token() else { continue };
                    report_token(cx, keyword, throw, "`NotImplementedException` is thrown here").emit();
                }
            }
        }
    }
}
