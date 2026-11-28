use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{FSTRING, FSTRING_MIDDLE, FSTRING_START, REPLACEMENT_FIELD, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxToken;

use super::info;

/// `f"done"`: an f-string without replacement fields is a plain string with a prefix that
/// promises more, often left over from an edit or written where a field was forgotten.
/// Implicitly concatenated parts count together, so `f"{a} " f"and b"` is fine.
///
/// The fix removes the `f` and turns doubled braces into single ones, which gives the same
/// string.
pub(crate) struct FstringWithoutPlaceholders(RuleInfo);

impl FstringWithoutPlaceholders {
    pub(crate) fn new() -> Self {
        Self(info(
            "fstring-without-placeholders",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an f-string has no replacement fields",
        ))
    }
}

impl Default for FstringWithoutPlaceholders {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FstringWithoutPlaceholders {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[STRING_LIT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(STRING_LIT) {
            let fstrings: Vec<_> = literal.children().filter(|n| n.kind() == FSTRING).collect();
            if fstrings.is_empty() || literal.descendants().any(|n| n.kind() == REPLACEMENT_FIELD) {
                continue;
            }
            let mut edits = Vec::new();
            for token in fstrings.iter().flat_map(|f| f.child_tokens()) {
                let kind = token.kind();
                if kind == FSTRING_START {
                    let prefix: String = String::from_utf8_lossy(token.text())
                        .chars()
                        .filter(|c| !matches!(c, 'f' | 'F'))
                        .collect();
                    edits.push(edit(token, prefix));
                } else if kind == FSTRING_MIDDLE
                    && (token.text().contains(&b'{') || token.text().contains(&b'}'))
                {
                    let text = String::from_utf8_lossy(token.text()).replace("{{", "{").replace("}}", "}");
                    edits.push(edit(token, text));
                }
            }
            cx.report(literal, "this f-string has no replacement fields")
                .fix(Applicability::Safe, "remove the `f` prefix", edits)
                .emit();
        }
    }
}

fn edit(token: SyntaxToken<'_>, replacement: String) -> Edit {
    let range = token.text_range();
    Edit { span: Span::new(range.start, range.end), replacement }
}
