use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{NAME, PERMITS_KW, RECORD_KW, SEALED_KW, VAR_KW, WHEN_KW, YIELD_KW};
use tx0_rule::{Context, Rule};

use super::info;

/// `var`, `yield`, `record`, `sealed`, `permits` and `when` became keywords in some places
/// of the language after Java 8, and stay names everywhere else. Code that declares a
/// variable, method or field with one of them is confusing to read, and some uses stop
/// compiling: a method named `yield` cannot be called without a qualifier, and a type named
/// `var` or `record` cannot be declared at all.
pub(crate) struct KeywordAsName(RuleInfo);

impl KeywordAsName {
    pub(crate) fn new() -> Self {
        Self(info(
            "contextual-keyword-name",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a declaration is named with a word that later Java versions made a keyword",
        ))
    }
}

impl Default for KeywordAsName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeywordAsName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(NAME)
            .filter(|n| {
                n.first_token().is_some_and(|t| {
                    [VAR_KW, YIELD_KW, RECORD_KW, SEALED_KW, PERMITS_KW, WHEN_KW].contains(&t.kind())
                })
            })
            .collect();
        for name in found {
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(name, format!("`{text}` is a keyword in parts of the language since Java 10 or later"))
                .emit();
        }
    }
}
