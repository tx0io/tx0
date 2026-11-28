use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG, ARG_LIST, OBJECT_CREATION};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, string_value, unparen};
use crate::types::{type_child, type_text};

use super::info;

/// `ArgumentException(string message, string paramName)` takes the message first, while
/// `ArgumentNullException` and `ArgumentOutOfRangeException` take the parameter name first.
/// Mixing them up puts the sentence into `ParamName` and the name into the message. The rule
/// reports `ArgumentException` with `nameof(...)` as its first argument, and the other two
/// with a first argument that is a string literal containing a space.
pub(crate) struct SwappedArgumentExceptionArguments(RuleInfo);

impl SwappedArgumentExceptionArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "swapped-argument-exception-arguments",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an argument exception gets a sentence where it takes the parameter name, or a parameter name where it takes the message",
        ))
    }
}

impl Default for SwappedArgumentExceptionArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwappedArgumentExceptionArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Argument"]) {
            return;
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            let Some(ty) = type_child(new).map(type_text) else { continue };
            let ty = ty.strip_prefix("System.").unwrap_or(&ty).to_owned();
            let Some(args) = new.child(ARG_LIST) else { continue };
            let values: Vec<_> = args.children().filter(|a| a.kind() == ARG).collect();
            let Some(first) = values.first().and_then(|a| a.first_child()).map(unparen) else { continue };
            if values.first().is_some_and(|a| a.child_tokens().any(|t| t.kind() == tx0_csharp::kind::IDENT)) {
                continue;
            }
            let nameof = Call::of(first).is_some_and(|c| c.named("nameof") && c.receiver.is_none());
            let sentence = string_value(first).is_some_and(|s| s.trim().contains(' '));
            let wrong = match ty.as_str() {
                "ArgumentException" => nameof && values.len() <= 2,
                "ArgumentNullException" | "ArgumentOutOfRangeException" => sentence,
                _ => false,
            };
            if wrong {
                let expected = if ty == "ArgumentException" { "the message" } else { "the parameter name" };
                cx.report(first, format!("the first argument of `{ty}` is {expected}")).emit();
            }
        }
    }
}
