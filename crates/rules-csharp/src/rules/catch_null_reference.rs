use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CATCH_CLAUSE, CATCH_DECL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::{type_child, type_text};

/// These exceptions signal a bug in the code that throws them; catching them hides the bug
/// and may leave state half updated. A null check or a bounds check where the value is used
/// says what is expected.
pub(crate) struct CatchNullReference(RuleInfo);

impl CatchNullReference {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-null-reference",
            Tier::Recommended,
            Level::Warning,
            &["smell", "cwe-395"],
            "a `NullReferenceException` or `IndexOutOfRangeException` is caught instead of prevented",
        ))
    }
}

impl Default for CatchNullReference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchNullReference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(ty) = clause.child(CATCH_DECL).and_then(type_child) else { continue };
            let name = type_text(ty);
            let simple = name.rsplit('.').next().unwrap_or(&name);
            if matches!(simple, "NullReferenceException" | "IndexOutOfRangeException") {
                cx.report(ty, format!("`{simple}` is caught instead of prevented")).emit();
            }
        }
    }
}
