use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_python::kind::{DICT_ENTRY, EXPR_STMT, STRING_LIT, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info_with;

/// A message, key or path written out in several places has to be changed in all of them,
/// and a typo in one copy goes unnoticed; a constant gives it one place. Counted are plain
/// string literals of at least `min-length` characters, compared as written, except
/// docstrings, keys of dict displays and subscripts; the finding is placed on the first
/// occurrence once a string appears `min-count` times.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct RepeatedStringLiteral(RuleInfo);

impl RepeatedStringLiteral {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "repeated-string-literal",
            Tier::All,
            Level::Note,
            &["maintainability"],
            "the same string literal is written several times in one file",
            &[
                ("min-count", ParamValue::Integer(4), "how many times a string must appear to be reported"),
                ("min-length", ParamValue::Integer(10), "the shortest string that is counted"),
            ],
        ))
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[STRING_LIT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        let min_count = usize::try_from(cx.integer("min-count")).unwrap_or(usize::MAX);
        let min_length = usize::try_from(cx.integer("min-length")).unwrap_or(usize::MAX);
        let mut counts: Vec<(SyntaxNode<'_>, usize)> = Vec::new();
        let mut index: std::collections::HashMap<&[u8], usize> = std::collections::HashMap::new();
        for literal in cx.nodes_of(STRING_LIT) {
            let text = literal.text();
            // The quotes and prefix take at least two bytes.
            if text.len() < min_length + 2 || literal.first_child().is_some() {
                continue;
            }
            let Some(parent) = literal.parent() else { continue };
            if parent.kind() == EXPR_STMT
                || (parent.kind() == DICT_ENTRY && parent.first_child() == Some(literal))
                || parent.kind() == SUBSCRIPT_EXPR
                || !text.iter().any(u8::is_ascii_alphabetic)
            {
                continue;
            }
            if let Some(&at) = index.get(text) {
                counts[at].1 += 1;
            } else {
                index.insert(text, counts.len());
                counts.push((literal, 1));
            }
        }
        for (first, count) in counts {
            if count >= min_count {
                let text = cx.one_line(first);
                cx.report(first, format!("the string {text} is written {count} times in this file")).emit();
            }
        }
    }
}
