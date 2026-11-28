use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{CHAR_LITERAL, CLASS_TYPE, LITERAL, NEW_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;

/// `new StringBuilder('[')` does not start the builder with `[`: there is no constructor
/// that takes a `char`, so the character is widened to an `int` and taken as the initial
/// capacity. The builder starts empty. `new StringBuilder("[")` starts it with the text.
pub(crate) struct CharAsCapacity(RuleInfo);

impl CharAsCapacity {
    pub(crate) fn new() -> Self {
        Self(info(
            "char-as-capacity",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a character passed to a string builder's constructor sets its capacity, not its content",
        ))
    }
}

impl Default for CharAsCapacity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CharAsCapacity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for new in cx.nodes_of(NEW_EXPR) {
            let Some(ty) = new.child(CLASS_TYPE) else { continue };
            if !names_type(&scopes, ty, "java.lang.StringBuilder")
                && !names_type(&scopes, ty, "java.lang.StringBuffer")
            {
                continue;
            }
            let Some(args) = new.child(tx0_java::kind::ARG_LIST) else { continue };
            let mut list = args.children();
            let (Some(arg), None) = (list.next(), list.next()) else { continue };
            let Some(token) = arg.first_token().filter(|t| arg.kind() == LITERAL && t.kind() == CHAR_LITERAL)
            else {
                continue;
            };
            let text = String::from_utf8_lossy(token.text()).into_owned();
            let inner = &text[1..text.len().saturating_sub(1)];
            let string = if inner == "\"" {
                "\"\\\"\"".to_owned()
            } else if inner == "\\'" {
                "\"'\"".to_owned()
            } else {
                format!("\"{inner}\"")
            };
            cx.report(arg, format!("`{text}` is taken as the initial capacity, not as the first character"))
                .note("there is no constructor for a `char`; it is widened to an `int`")
                .fix(
                    Applicability::Unsafe,
                    format!("pass the string {string}"),
                    vec![replace(arg, string.clone())],
                )
                .emit();
        }
    }
}
