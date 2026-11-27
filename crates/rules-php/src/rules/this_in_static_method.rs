use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ANON_CLASS, ARROW_FN, CLOSURE, METHOD_DECL, STATIC_KW, VARIABLE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{has_modifier, variable_name};

/// `$this` in a static method: a static method runs without an object, so using `$this`
/// is an error when the method runs. Closures and anonymous classes inside the method are
/// left alone, since they can be bound to an object later.
pub(crate) struct ThisInStaticMethod(RuleInfo);

impl ThisInStaticMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "this-in-static-method",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`$this` is used in a static method",
        ))
    }
}

impl Rule for ThisInStaticMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for var in cx.nodes_of(VARIABLE) {
            if variable_name(var) != Some("this") {
                continue;
            }
            let Some(owner) =
                var.ancestors().find(|a| matches!(a.kind(), METHOD_DECL | CLOSURE | ARROW_FN | ANON_CLASS))
            else {
                continue;
            };
            if owner.kind() != METHOD_DECL || !has_modifier(owner, STATIC_KW) {
                continue;
            }
            cx.report(var, "`$this` is used in a static method")
                .note("a static method has no object; use `self::` or `static::`, or make the method non-static")
                .emit();
        }
    }
}
