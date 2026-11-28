use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, FINAL_KW, METHOD_DECL, NAME, STATIC_KW, SUPER_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{body, has_modifier, has_supertype, is_method, owner_type};
use crate::syntax::Call;

/// A `clone()` of a class that is not final and does not call `super.clone()` creates
/// the copy with `new`, so a subclass that inherits it gets copies of the wrong class:
/// `(Sub) sub.clone()` fails with a `ClassCastException`.
///
/// Reported for classes that are not final and implement `Cloneable` themselves. A call of
/// a method of the class whose name mentions cloning, which may call `super.clone()` in
/// turn, is taken as doing so.
pub(crate) struct CloneWithoutSuper(RuleInfo);

impl CloneWithoutSuper {
    pub(crate) fn new() -> Self {
        Self(info(
            "clone-without-super",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`clone()` of a class that can be extended does not call `super.clone()`",
        ))
    }
}

impl Default for CloneWithoutSuper {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CloneWithoutSuper {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD_DECL) {
            if !is_method(method, "clone", 0)
                || has_modifier(method, STATIC_KW)
                || has_modifier(method, FINAL_KW)
            {
                continue;
            }
            let Some(class) = owner_type(method).filter(|o| o.kind() == CLASS_DECL) else { continue };
            if has_modifier(class, FINAL_KW) || !has_supertype(class, "Cloneable") {
                continue;
            }
            let Some(block) = body(method) else { continue };
            let calls_super = block.descendants().filter_map(Call::of).any(|c| {
                let own = c.receiver.is_none()
                    && String::from_utf8_lossy(c.name.text()).to_ascii_lowercase().contains("clone");
                own || (c.named("clone") && c.receiver.is_some_and(|r| r.kind() == SUPER_EXPR))
            });
            if calls_super {
                continue;
            }
            let Some(name) = method.child(NAME) else { continue };
            cx.report(name, "`clone()` does not call `super.clone()`")
                .note("a subclass that inherits it gets copies of this class instead of its own")
                .emit();
        }
    }
}
