use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_DECL, NAME, PRIVATE_KW, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, is_method, parameters, returns_void, simple_name};
use crate::scope::type_child;

/// Serialization calls `writeObject(ObjectOutputStream)`, `readObject(ObjectInputStream)`
/// and `readObjectNoData()` only when they are declared `private`, not `static`, and
/// return `void`. A method that looks like one of them but is public, static or returns
/// something is never called by serialization: the class is written and read with the
/// default format, and whatever the method was meant to do does not happen.
pub(crate) struct IgnoredSerializationHook(RuleInfo);

impl IgnoredSerializationHook {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-serialization-hook",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `writeObject`, `readObject` or `readObjectNoData` method has a signature serialization does not call",
        ))
    }
}

impl Default for IgnoredSerializationHook {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredSerializationHook {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD_DECL) {
            let stream = |expected: &[u8]| {
                parameters(method).first().and_then(|p| type_child(*p)).and_then(simple_name)
                    == Some(expected)
            };
            let hook = (is_method(method, "writeObject", 1) && stream(b"ObjectOutputStream"))
                || (is_method(method, "readObject", 1) && stream(b"ObjectInputStream"))
                || is_method(method, "readObjectNoData", 0);
            if !hook {
                continue;
            }
            let mut wrong = Vec::new();
            if !has_modifier(method, PRIVATE_KW) {
                wrong.push("not `private`");
            }
            if has_modifier(method, STATIC_KW) {
                wrong.push("`static`");
            }
            if !returns_void(method) {
                wrong.push("not `void`");
            }
            if wrong.is_empty() {
                continue;
            }
            let Some(name) = method.child(NAME) else { continue };
            let text = cx.text_of(name).to_owned();
            cx.report(
                name,
                format!("serialization never calls this `{text}`: it is {}", wrong.join(" and ")),
            )
            .note("declare it `private void` and not `static`")
            .emit();
        }
    }
}
