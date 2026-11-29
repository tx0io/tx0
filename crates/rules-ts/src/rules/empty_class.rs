use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CLASS_BODY, CLASS_DECL, DECORATOR, EXTENDS_CLAUSE, IMPLEMENTS_CLAUSE, NAME};

use super::info;

/// A class without members, base class or decorators produces objects with nothing on
/// them. It is a leftover, a placeholder, or a type that an interface or type alias
/// expresses without generating code.
///
/// Reported are class declarations with an empty body, no `extends` or `implements` clause
/// and no decorators.
pub(crate) struct EmptyClass(RuleInfo);

impl EmptyClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-class",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class declares no members and extends nothing",
        ))
    }
}

impl Default for EmptyClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(body) = class.child(CLASS_BODY) else { continue };
            if body.children().next().is_some() || crate::syntax::contains_comment(body) {
                continue;
            }
            if class.children().any(|c| [EXTENDS_CLAUSE, IMPLEMENTS_CLAUSE, DECORATOR].contains(&c.kind())) {
                continue;
            }
            let target = class.child(NAME).unwrap_or(class);
            cx.report(target, "this class has no members").emit();
        }
    }
}
