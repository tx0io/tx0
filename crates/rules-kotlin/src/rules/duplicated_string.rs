use std::collections::BTreeMap;

use tx0_config::{RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::syntax::*;

/// A string written in several places, such as a key, a message or a path, must be changed in
/// all of them at once; a constant names it and keeps it in one place. Strings in annotations
/// and imports are left alone, as are short ones.
pub(crate) struct DuplicatedString(RuleInfo);

impl DuplicatedString {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "repeated-string-literal",
            Tier::Strict,
            &["maintainability"],
            "the same string literal is written several times in a file",
            &[
                ("threshold", 3, "the number of occurrences from which a string is reported"),
                ("min_length", 10, "the shortest string considered, in characters"),
            ],
        ))
    }
}

impl Default for DuplicatedString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicatedString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let threshold = usize::try_from(cx.integer("threshold")).unwrap_or(3).max(2);
        let min_length = usize::try_from(cx.integer("min_length")).unwrap_or(10);
        let mut seen: BTreeMap<String, Vec<SyntaxNode<'_>>> = BTreeMap::new();
        for node in cx.nodes_of(STRING_TEMPLATE) {
            let Some(value) = string_value(node) else { continue };
            if value.chars().count() < min_length || node.ancestors().any(|a| a.kind() == ANNOTATION) {
                continue;
            }
            if node.ancestors().any(|a| a.kind() == PROPERTY_DECL && has_modifier(a, CONST_KW)) {
                continue;
            }
            seen.entry(value.to_owned()).or_default().push(node);
        }
        for (value, nodes) in seen {
            if nodes.len() < threshold {
                continue;
            }
            let shown: String = value.chars().take(40).collect();
            cx.report(nodes[0], format!("\"{shown}\" is written {} times in this file", nodes.len()))
                .note("name it with a constant")
                .emit();
        }
    }
}
