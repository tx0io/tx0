use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_BODY, DECLARATOR, ENUM_BODY, FIELD_DECL, NAME, PRIVATE_KW};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{Occurrences, annotated, has_modifier, hidden_access};

/// A private field that nothing reads or writes is dead weight: it takes memory in every
/// object and makes readers wonder what it is for.
///
/// A field counts as used when its name occurs anywhere else in the file, as an identifier
/// or as the whole of a string literal, as reflection names fields. Left alone are fields
/// with annotations, which frameworks read; the fields of serialization; and files that use
/// Lombok or declare `native` methods, which reach fields in ways the file does not show.
pub(crate) struct UnusedPrivateField(RuleInfo);

impl UnusedPrivateField {
    pub(crate) fn new() -> Self {
        Self(info(
            "dead-private-field",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "nothing in its file reads or writes a private field",
        ))
    }
}

impl Default for UnusedPrivateField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedPrivateField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let fields: Vec<_> = cx
            .nodes_of(FIELD_DECL)
            .filter(|f| has_modifier(*f, PRIVATE_KW) && !annotated(*f, &[]))
            .filter(|f| f.parent().is_some_and(|b| b.kind() == CLASS_BODY || b.kind() == ENUM_BODY))
            .collect();
        if fields.is_empty() || hidden_access(cx) {
            return;
        }
        let occurrences = Occurrences::of(cx);
        let text = cx.tree().text();
        let mut found = Vec::new();
        for field in fields {
            for decl in field.children().filter(|d| d.kind() == DECLARATOR) {
                let Some(name) = decl.child(NAME) else { continue };
                let word = name.text();
                let Ok(word_str) = std::str::from_utf8(word) else { continue };
                if word == b"serialVersionUID" || word == b"serialPersistentFields" {
                    continue;
                }
                if occurrences.count(text, word) == 1 && !occurrences.in_string(text, word_str) {
                    found.push((name, word_str.to_owned()));
                }
            }
        }
        for (name, word) in found {
            cx.report(name, format!("the private field `{word}` is never used")).emit();
        }
    }
}
