use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, METHOD_DECL, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{empty_block, name_of};

/// A method with an empty body and no comment leaves the reader guessing: is the method
/// meant to do nothing, is it unfinished, or should it throw because it is not supported?
/// A comment that says so, or an `UnsupportedOperationException`, answers that.
pub(crate) struct EmptyMethod(RuleInfo);

impl EmptyMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-method",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a method has an empty body without a comment",
        ))
    }
}

impl Default for EmptyMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(METHOD_DECL)
            .filter(|m| m.child(BLOCK).is_some_and(empty_block))
            .map(|m| (m.child(NAME).unwrap_or(m), name_of(m).unwrap_or("this method").to_owned()))
            .collect();
        for (node, name) in found {
            cx.report(node, format!("`{name}` has an empty body and no comment saying why")).emit();
        }
    }
}
