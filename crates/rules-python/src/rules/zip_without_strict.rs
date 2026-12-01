use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, ProjectFile, Rule, Triggers};

use crate::api::{arguments, builtin_callee, has_unpacked_keywords, keyword};
use crate::scope::Scopes;

use super::info;

/// `zip` stops at the shortest iterable, so if one list is shorter than expected the extra
/// items of the others are dropped without notice. Since Python 3.10, `strict=True` makes a
/// mismatch raise `ValueError`, and `strict=False` says that cutting off is meant. Reported
/// are calls of the builtin `zip` with at least two arguments and no `strict` or
/// `**kwargs`.
///
/// Reported only where the project requires Python 3.10 or later.
pub(crate) struct ZipWithoutStrict(RuleInfo);

impl ZipWithoutStrict {
    pub(crate) fn new() -> Self {
        Self(info(
            "zip-without-strict",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`zip` is called on several iterables without `strict`, so a length mismatch is silently cut off",
        ))
    }
}

impl Default for ZipWithoutStrict {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ZipWithoutStrict {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PYTHON_PROJECT)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::version::at_least(cx, 10) {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if call.first_child().is_none_or(|c| c.text() != b"zip") || arguments(call).len() < 2 {
                continue;
            }
            if keyword(call, b"strict").is_some() || has_unpacked_keywords(call) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if builtin_callee(scopes, call) == Some("zip") {
                cx.report(call, "without `strict`, `zip` drops the extra items of longer iterables").emit();
            }
        }
    }
}
