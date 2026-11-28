use tx0_config::{RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info_with;

/// A type with many functions usually has several responsibilities, which makes it hard to
/// understand and to change without breaking something else. Counts the functions declared
/// directly in a class body, or at the top level of a file. The maximum is the parameter `max`,
/// 30 by default.
pub(crate) struct LargeClass(RuleInfo);

impl LargeClass {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "too-many-functions",
            Tier::Strict,
            &["maintainability"],
            "a class, object or file declares more functions than the configured maximum",
            &[("max", 30, "the most functions a class, object or file may declare")],
        ))
    }
}

impl Default for LargeClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LargeClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        for body in cx.nodes_of(CLASS_BODY) {
            let count = body.children().filter(|c| c.kind() == FUN_DECL).count();
            if count <= max {
                continue;
            }
            let Some(owner) = body.parent() else { continue };
            let at = owner.child(NAME).unwrap_or(owner);
            cx.report(at, format!("this declares {count} functions, more than {max}"))
                .note("split it by responsibility")
                .emit();
        }
        let root = cx.tree().root();
        let count = root.children().filter(|c| c.kind() == FUN_DECL).count();
        if count > max {
            let first = root.children().find(|c| c.kind() == FUN_DECL).unwrap_or(root);
            cx.report(first, format!("the file declares {count} top-level functions, more than {max}"))
                .note("split it by responsibility")
                .emit();
        }
    }
}
