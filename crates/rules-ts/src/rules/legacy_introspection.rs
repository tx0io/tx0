use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{MEMBER_EXPR, NAME_REF};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{member, recovered};

/// `obj.__proto__`, `arguments.callee`, `obj.__defineGetter__(...)`: these are leftovers of
/// early JavaScript engines. `arguments.callee` and `arguments.caller` throw in strict code
/// and in classes and modules; `__proto__` and the `__define*__` and `__lookup*__` methods
/// exist only for compatibility and do not work on objects without a prototype.
///
/// The standard replacements are `Object.getPrototypeOf` and `Object.setPrototypeOf`,
/// `Object.defineProperty` and `Object.getOwnPropertyDescriptor`, and a named function
/// instead of `arguments.callee`. `arguments` must be the implicit one of a function, not
/// a variable of that name.
pub(crate) struct LegacyIntrospection(RuleInfo);

impl LegacyIntrospection {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-introspection",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "code reaches for `__proto__`, `arguments.callee` or another pre-standard property",
        ))
    }
}

impl Default for LegacyIntrospection {
    fn default() -> Self {
        Self::new()
    }
}

const LEGACY: [&str; 5] =
    ["__proto__", "__defineGetter__", "__defineSetter__", "__lookupGetter__", "__lookupSetter__"];

impl Rule for LegacyIntrospection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[MEMBER_EXPR]).text(&["__", "arguments"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // The legacy properties start with `__`; the others are read from `arguments`.
        let text = cx.text();
        if !text.contains("__") && !text.contains("arguments") {
            return;
        }
        let mut scopes = None;
        for access in cx.nodes_of(MEMBER_EXPR) {
            let Some((object, name)) = member(access) else { continue };
            let message = if LEGACY.contains(&name) {
                format!("`{name}` is a pre-standard property kept only for compatibility")
            } else if (name == "callee" || name == "caller")
                && object.kind() == NAME_REF
                && object.text() == b"arguments"
            {
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if matches!(scopes.resolve(object), Target::Variable(_)) {
                    continue;
                }
                format!("`arguments.{name}` throws in strict code, classes and modules")
            } else {
                continue;
            };
            if recovered(access) {
                continue;
            }
            cx.report(access, message).emit();
        }
    }
}
