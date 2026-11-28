use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{
    ANON_CLASS, CLASS_BODY, CLASS_DECL, ENUM_DECL, INCLUDE_EXPR, METHOD_DECL, PRIVATE_KW, TRAIT_USE,
};
use tx0_rule::{Context, Rule};

use super::info;
use super::unused_private_member::Mentions;
use crate::syntax::{declared_name, has_modifier};

/// A private method that nothing in its class calls: only the class can call it, so it is
/// dead code, or the call that was meant to reach it goes elsewhere. Calls through
/// strings, as in callbacks like `[$this, 'name']`, count as calls. Classes with `__call`,
/// or that use traits or include templates, which can call the method too, are left
/// alone, and so are traits, whose private methods belong to the classes that use them,
/// and PHP's magic methods.
pub(crate) struct UnusedPrivateMethod(RuleInfo);

impl UnusedPrivateMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-private-method",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a private method is never called in its class",
        ))
    }
}

impl Rule for UnusedPrivateMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let classes: Vec<_> =
            [CLASS_DECL, ENUM_DECL, ANON_CLASS].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
        for class in classes {
            let Some(body) = class.child(CLASS_BODY) else { continue };
            // A trait the class uses can reach its private members, and so can a template
            // the class includes.
            if body.children().any(|m| m.kind() == TRAIT_USE)
                || class.descendants().any(|n| n.kind() == INCLUDE_EXPR)
            {
                continue;
            }
            let mentions = Mentions::of(class);
            if mentions.magic {
                continue;
            }
            for method in body.children().filter(|m| m.kind() == METHOD_DECL && has_modifier(*m, PRIVATE_KW))
            {
                let Some(name) = declared_name(method) else { continue };
                let text = String::from_utf8_lossy(name.text()).into_owned();
                if text.starts_with("__") || mentions.method(&text) {
                    continue;
                }
                cx.report(name, format!("the private method `{text}` is never called"))
                    .note("nothing outside the class can call it; remove it or call it")
                    .emit();
            }
        }
    }
}
