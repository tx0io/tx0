use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{LITERAL, METHOD_CALL, STRING_LITERAL};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, recovered, unparen};
use crate::types::{STRING, type_of};

/// `line.split(".")` returns an empty array: `split` takes a regular expression, and `.`
/// matches every character. `split("|")` splits between every two characters, `split("$")`
/// does not split at all, and `split("+")`, `split("*")` and `split("?")` throw. Escaped,
/// as in `split("\\.")`, the character stands for itself.
///
/// Only receivers known to be strings are reported. The fix escapes the character, which
/// changes the result to the one meant, so it is offered as unsafe.
pub(crate) struct SplitMetacharacter(RuleInfo);

impl SplitMetacharacter {
    pub(crate) fn new() -> Self {
        Self(info(
            "split-metacharacter",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a string is split at a single regular expression metacharacter",
        ))
    }
}

impl Default for SplitMetacharacter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SplitMetacharacter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            if !call.named("split") || !(1..=2).contains(&call.arg_count()) || recovered(expr) {
                continue;
            }
            let Some(receiver) = call.receiver else { continue };
            let Some(arg) = call.arguments().next().map(unparen) else { continue };
            let literal =
                arg.kind() == LITERAL && arg.first_token().is_some_and(|t| t.kind() == STRING_LITERAL);
            if !literal {
                continue;
            }
            let text = cx.text_of(arg);
            let effect = match text {
                "\".\"" => "matches every character, so the result is empty",
                "\"|\"" => "matches the empty string, so the result is every character on its own",
                "\"$\"" | "\"^\"" => "matches only at an end of the string, so nothing is split",
                "\"+\"" | "\"*\"" | "\"?\"" => {
                    "is not a valid regular expression on its own, so the call throws"
                }
                _ => continue,
            };
            if type_of(&scopes, receiver) != Some(STRING) {
                continue;
            }
            let character = &text[1..2];
            cx.report(arg, format!("`split` takes a regular expression, in which `{character}` {effect}"))
                .note(format!("`\"\\\\{character}\"` splits at the character itself"))
                .fix(
                    Applicability::Unsafe,
                    "escape the character",
                    vec![replace(arg, format!("\"\\\\{character}\""))],
                )
                .emit();
        }
    }
}
