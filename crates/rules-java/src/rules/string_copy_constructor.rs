use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::ARG_LIST;

use super::support::news_of;
use crate::scope::Scopes;
use crate::types::{STRING, type_of};

/// Strings are immutable, so `new String("text")` or `new String(name)` only makes a
/// second object with the same characters, which takes memory and defeats `==` on
/// interned literals. The original string serves the same purpose.
///
/// Reported is `new String(x)` with a single argument of type `String`.
pub(crate) struct StringCopyConstructor(RuleInfo);

impl StringCopyConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-copy-constructor",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a string is copied with new String, which only makes a duplicate",
        ))
    }
}

impl Default for StringCopyConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringCopyConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR]).tokens(&["String"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for new in news_of(cx, &["String"]) {
            let args: Vec<_> = new.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default();
            if args.len() == 1 && type_of(&scopes, args[0]) == Some(STRING) {
                found.push((new, "this copies a string, which is immutable anyway"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
