use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ACCESSOR, ACCESSOR_LIST, NAME, PROPERTY_DECL};
use tx0_rule::{Context, Rule};

use crate::syntax::name_text;

use super::info;

/// A property that can be written but not read surprises callers, who cannot check what they
/// set, and tools that read every property. A method such as `SetPassword` states the
/// one-way intent more clearly.
pub(crate) struct WriteOnlyProperty(RuleInfo);

impl WriteOnlyProperty {
    pub(crate) fn new() -> Self {
        Self(info(
            "write-only-property",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a property has a setter but no getter",
        ))
    }
}

impl Default for WriteOnlyProperty {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WriteOnlyProperty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for prop in cx.nodes_of(PROPERTY_DECL) {
            let Some(list) = prop.child(ACCESSOR_LIST) else { continue };
            let keywords: Vec<&[u8]> = list
                .children()
                .filter(|a| a.kind() == ACCESSOR)
                .filter_map(|a| {
                    a.child_tokens()
                        .map(tx0_syntax::SyntaxToken::text)
                        .find(|t| matches!(*t, b"get" | b"set" | b"init"))
                })
                .collect();
            if !keywords.is_empty() && !keywords.contains(&&b"get"[..]) {
                let name = name_text(prop);
                cx.report(prop.child(NAME).unwrap_or(prop), format!("`{name}` can be set but not read"))
                    .emit();
            }
        }
    }
}
