use std::collections::BTreeMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{EXPORT_DECL, IMPORT_DECL, JSX_ATTRIBUTE, LITERAL, LITERAL_TYPE, STRING};

use super::{info, shape};
use crate::syntax::string_value;

/// The same string written many times in a file, such as an event name, a CSS class or an
/// error message, has to be changed in every place at once, and a typo in one of them goes
/// unnoticed. A named constant keeps one copy.
///
/// String literals of at least ten characters are counted per file, except module names in
/// imports and exports, literal types and JSX attribute values. A string that appears more
/// often than the parameter `max` allows (2 by default) is reported once, at its first
/// occurrence.
pub(crate) struct RepeatedStringLiteral(RuleInfo);

impl RepeatedStringLiteral {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "repeated-string-literal",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "the same string literal is written more often than the configured maximum in a file",
        );
        info.params =
            vec![shape::integer_param("max", 2, "the most times a string may be written in one file")];
        Self(info)
    }
}

impl Default for RepeatedStringLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedStringLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        let mut seen: BTreeMap<String, (tx0_syntax::SyntaxNode<'_>, usize)> = BTreeMap::new();
        for literal in cx.nodes_of(LITERAL) {
            // Ten characters and the quotes take at least twelve bytes, escaped or not.
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING && t.text().len() >= 12)
            else {
                continue;
            };
            let Some(parent) = literal.parent() else { continue };
            if [IMPORT_DECL, EXPORT_DECL, LITERAL_TYPE, JSX_ATTRIBUTE].contains(&parent.kind()) {
                continue;
            }
            let Some(value) = string_value(token.text()) else { continue };
            if value.chars().count() < 10 {
                continue;
            }
            seen.entry(value).and_modify(|(_, n)| *n += 1).or_insert((literal, 1));
        }
        let mut found: Vec<_> = seen.into_values().filter(|(_, n)| *n > max).collect();
        found.sort_by_key(|(node, _)| node.id().0);
        for (node, count) in found {
            cx.report(node, format!("this string is written {count} times in the file; name it once")).emit();
        }
    }
}
