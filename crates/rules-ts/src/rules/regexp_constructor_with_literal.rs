use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::patterns;

/// A pattern known when the code is written reads better as a literal: it needs no double
/// escaping of backslashes, and errors in it are reported when the file is parsed rather
/// than when the line runs.
///
/// Reported are `RegExp` calls and `new RegExp` expressions whose pattern and flags are
/// string literals.
pub(crate) struct RegexpConstructorWithLiteral(RuleInfo);

impl RegexpConstructorWithLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "regexp-constructor-with-literal",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`new RegExp` is given a string literal where a regular expression literal says the same",
        ))
    }
}

impl Default for RegexpConstructorWithLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexpConstructorWithLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            if found.literal || found.flags.is_none() {
                continue;
            }
            let node = cx.tree().node(found.node);
            if crate::syntax::arguments(node).iter().all(|a| crate::syntax::string_constant(*a).is_some()) {
                cx.report(node, "this pattern is a literal, which a `/.../` literal writes directly").emit();
            }
        }
    }
}
