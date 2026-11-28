use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{LOCAL_DECL, NAME, PARAM, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::name_text;

use super::info;

/// .NET names locals and parameters in camelCase, so that they stand apart from types,
/// properties and methods, which are `PascalCase`. Names written entirely in capitals, such as
/// `ID` or `X`, are left alone.
pub(crate) struct LocalNameCasing(RuleInfo);

impl LocalNameCasing {
    pub(crate) fn new() -> Self {
        Self(info(
            "local-name-casing",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a local variable or parameter starts with a capital letter",
        ))
    }
}

impl Default for LocalNameCasing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocalNameCasing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let locals =
            cx.nodes_of(LOCAL_DECL).flat_map(|d| d.children().filter(|c| c.kind() == VAR_DECLARATOR));
        let names: Vec<SyntaxNode<'_>> =
            locals.chain(cx.nodes_of(PARAM)).filter_map(|d| d.child(NAME)).collect();
        for name in names {
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let upper_start = text.chars().next().is_some_and(|c| c.is_ascii_uppercase());
            if upper_start && text.chars().any(|c| c.is_ascii_lowercase()) {
                let shown = name_text(name.parent().unwrap_or(name));
                cx.report(name, format!("`{shown}` starts with a capital letter")).emit();
            }
        }
    }
}
