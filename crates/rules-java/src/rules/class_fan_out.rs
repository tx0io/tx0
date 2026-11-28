use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{
    CLASS_DECL, CLASS_TYPE, ENUM_DECL, NAME, NAME_TOKENS, RECORD_DECL, SOURCE_FILE, TYPE_PARAM,
};
use tx0_rule::{Context, Rule};

use super::support::{info_with, limit, name_of};

/// A class that uses a great many other types depends on all of them: it changes when they
/// change, and it is hard to test or reuse on its own.
///
/// Counted are the distinct type names written in a top-level class, enum or record,
/// nested classes included, other than its own name, its type parameters and the most basic
/// types of `java.lang` (`String`, `Object`, the boxes and the like). A type above the
/// parameter `max`, 30 by default, is reported.
pub(crate) struct ClassFanOut(RuleInfo);

impl ClassFanOut {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "class-fan-out",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a class refers to more distinct types than the limit",
            &[("max", ParamValue::Integer(30), "the most distinct types a class may refer to")],
        ))
    }
}

impl Default for ClassFanOut {
    fn default() -> Self {
        Self::new()
    }
}

const BASIC: [&[u8]; 16] = [
    b"String",
    b"Object",
    b"Integer",
    b"Long",
    b"Short",
    b"Byte",
    b"Double",
    b"Float",
    b"Boolean",
    b"Character",
    b"Void",
    b"Number",
    b"Class",
    b"Override",
    b"CharSequence",
    b"Iterable",
];

impl Rule for ClassFanOut {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let mut found = Vec::new();
        let types: Vec<_> = cx.nodes_of(CLASS_TYPE).collect();
        for kind in [CLASS_DECL, ENUM_DECL, RECORD_DECL] {
            for class in cx.nodes_of(kind) {
                if class.parent().is_none_or(|p| p.kind() != SOURCE_FILE) {
                    continue;
                }
                let own: Vec<&[u8]> = std::iter::once(class)
                    .chain(class.descendants().filter(|d| d.kind() == TYPE_PARAM))
                    .filter_map(|d| {
                        d.child(NAME)
                            .and_then(tx0_syntax::SyntaxNode::first_token)
                            .map(tx0_syntax::SyntaxToken::text)
                    })
                    .collect();
                let range = class.text_range();
                let mut names: Vec<&[u8]> = types
                    .iter()
                    .filter(|t| t.text_range().start >= range.start && t.text_range().end <= range.end)
                    .filter_map(|t| t.child_tokens().filter(|k| NAME_TOKENS.contains(k.kind())).last())
                    .map(tx0_syntax::SyntaxToken::text)
                    .filter(|n| !BASIC.contains(n) && !own.contains(n))
                    .collect();
                names.sort_unstable();
                names.dedup();
                if names.len() > max {
                    found.push((class, names.len()));
                }
            }
        }
        found.sort_by_key(|(c, _)| c.id());
        for (class, count) in found {
            let name = name_of(class).unwrap_or("this class").to_owned();
            cx.report(
                class.child(NAME).unwrap_or(class),
                format!("`{name}` refers to {count} other types, more than {max}"),
            )
            .emit();
        }
    }
}
