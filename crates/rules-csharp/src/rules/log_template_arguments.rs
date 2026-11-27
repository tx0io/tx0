use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARRAY_CREATION, INTERPOLATED_STRING};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{calls_named, is_string_literal, string_value};
use crate::types::{is_array, type_of};

/// `logger.LogInformation("Order {Id} for {Customer}", id)` fills the placeholders by
/// position: with too few arguments the logger fails or writes the template unfilled, and
/// with too many the extra values are dropped. The calls checked are `Log`, `LogTrace`,
/// `LogDebug`, `LogInformation`, `LogWarning`, `LogError` and `LogCritical` with a literal
/// template; an exception, event id or log level before the template is skipped.
pub(crate) struct LogTemplateArguments(RuleInfo);

impl LogTemplateArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "log-template-arguments",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a log message template has a different number of placeholders than arguments",
        ))
    }
}

impl Default for LogTemplateArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LogTemplateArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const METHODS: [&str; 7] =
            ["LogTrace", "LogDebug", "LogInformation", "LogWarning", "LogError", "LogCritical", "Log"];
        for call in calls_named(cx, &METHODS) {
            if call.receiver.is_none() {
                continue;
            }
            let args: Vec<SyntaxNode<'_>> = call.arguments().collect();
            let Some(at) = args.iter().position(|a| is_string_literal(*a)) else { continue };
            if args.iter().take(at).any(|a| a.kind() == INTERPOLATED_STRING) || at > 3 {
                continue;
            }
            let Some(template) = string_value(args[at]) else { continue };
            let Some(holes) = placeholders(&template) else { continue };
            let given = args.len() - at - 1;
            if given == 1
                && args
                    .last()
                    .is_some_and(|a| type_of(*a).is_some_and(|t| is_array(&t)) || a.kind() == ARRAY_CREATION)
            {
                continue;
            }
            if holes != given {
                cx.report(
                    call.node,
                    format!("the message template has {holes} placeholders but {given} arguments are passed"),
                )
                .emit();
            }
        }
    }
}

/// The number of placeholders of a message template, `{Name}` or `{0}`, with `{{` and `}}`
/// escapes; `None` when braces do not match.
fn placeholders(template: &str) -> Option<usize> {
    let bytes = template.as_bytes();
    let (mut i, mut count) = (0, 0);
    while i < bytes.len() {
        match bytes[i] {
            b'{' if bytes.get(i + 1) == Some(&b'{') => i += 2,
            b'}' if bytes.get(i + 1) == Some(&b'}') => i += 2,
            b'{' => {
                i += template[i..].find('}')? + 1;
                count += 1;
            }
            b'}' => return None,
            _ => i += 1,
        }
    }
    Some(count)
}
