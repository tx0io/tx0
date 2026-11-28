use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_csharp::kind::{ATTRIBUTE, LITERAL, STRING_LITERAL};
use tx0_rule::{Context, Rule};

use super::info;

/// A string written out many times, such as a key, a header name or a message, has to be
/// changed in all places at once; a constant gives it one place and a name. The rule counts
/// regular string literals of at least `min_length` characters outside attributes and
/// reports the first occurrence of each one that appears more than `max_occurrences` times.
pub(crate) struct DuplicatedStringLiteral(RuleInfo);

impl DuplicatedStringLiteral {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "duplicated-string-literal",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the same string literal appears more often in a file than the configured maximum",
        );
        info.params = vec![
            Param {
                name: "max_occurrences".to_owned(),
                default: ParamValue::Integer(3),
                description: "how often the same literal may appear in a file".to_owned(),
            },
            Param {
                name: "min_length".to_owned(),
                default: ParamValue::Integer(8),
                description: "the shortest literal, in characters between the quotes, that counts".to_owned(),
            },
        ];
        Self(info)
    }
}

impl Default for DuplicatedStringLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicatedStringLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_occurrences")).unwrap_or(usize::MAX);
        let min = usize::try_from(cx.integer("min_length")).unwrap_or(usize::MAX);
        let mut seen: Vec<(&[u8], usize, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
        let mut index: std::collections::HashMap<&[u8], usize> = std::collections::HashMap::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING_LITERAL) else { continue };
            let text = token.text();
            if text.len() < min + 2
                || !text.starts_with(b"\"")
                || literal.ancestors().any(|a| a.kind() == ATTRIBUTE)
            {
                continue;
            }
            match index.get(text) {
                Some(&i) => seen[i].1 += 1,
                None => {
                    index.insert(text, seen.len());
                    seen.push((text, 1, literal));
                }
            }
        }
        for (text, count, first) in seen {
            if count > max {
                let shown = String::from_utf8_lossy(text).into_owned();
                cx.report(first, format!("{shown} appears {count} times in this file"))
                    .note("give it a named constant")
                    .emit();
            }
        }
    }
}
