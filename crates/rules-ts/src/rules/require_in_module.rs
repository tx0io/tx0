use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{DEFAULT_KW, EXPORT_ASSIGNMENT, EXPORT_DECL, EXPORT_KW, IMPORT_DECL};

use super::{calls, info};
use crate::scope::{Scopes, Target};

/// A file that uses `import` and `export` is an ES module, where `require` is not defined
/// by the language: it only works because a bundler or a compiler step translates it, and
/// the module it loads escapes the static analysis that imports get.
///
/// Reported are calls of `require` that is not declared in the file, in files with a
/// top-level `import` or `export`; `export =` marks a `CommonJS` module and does not count.
pub(crate) struct RequireInModule(RuleInfo);

impl RequireInModule {
    pub(crate) fn new() -> Self {
        Self(info(
            "require-in-module",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`require` loads a module in a file that uses `import` and `export`",
        ))
    }
}

impl Default for RequireInModule {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequireInModule {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["require"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let module = cx.tree().root().children().any(|s| {
            let kind = s.kind();
            kind == IMPORT_DECL
                || kind == EXPORT_DECL
                || (kind == EXPORT_ASSIGNMENT && s.child_token(DEFAULT_KW).is_some())
                || s.child_token(EXPORT_KW).is_some()
        });
        if !module {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["require"]) {
            let Some(callee) = calls::callee(call) else { continue };
            if calls::receiver(call).is_some() || !matches!(scopes.resolve(callee), Target::Unknown) {
                continue;
            }
            cx.report(callee, "`require` in an ES module; load it with `import`").emit();
        }
    }
}
