use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{DECLARE_KW, EXPORT_KW, LET_KW, VAR_DECL, VAR_KW};

use super::{info, shape};

/// An exported `let` or `var` can be reassigned by the module that declares it, and every
/// importer sees the change through its live binding, while importers cannot assign it
/// themselves. State shared that way changes under the feet of its readers; a `const`
/// with functions that change an object, or a getter, makes the changes explicit.
///
/// Declarations with `declare`, which only describe a variable defined elsewhere, are left
/// alone.
pub(crate) struct ExportedLet(RuleInfo);

impl ExportedLet {
    pub(crate) fn new() -> Self {
        Self(info(
            "exported-let",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a module exports a binding that can be reassigned",
        ))
    }
}

impl Default for ExportedLet {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExportedLet {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[VAR_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(VAR_DECL) {
            if decl.child_token(EXPORT_KW).is_none() || decl.child_token(DECLARE_KW).is_some() {
                continue;
            }
            let Some(keyword) = decl.child_token(LET_KW).or_else(|| decl.child_token(VAR_KW)) else {
                continue;
            };
            let message = format!(
                "this exported `{}` can be reassigned under its importers; export a `const`",
                String::from_utf8_lossy(keyword.text())
            );
            cx.report_span(shape::span_of(keyword), crate::symbol(decl), message).emit();
        }
    }
}
