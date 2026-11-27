use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_php::kind::{ARRAY_EXPR, ARRAY_KW, L_PAREN, R_PAREN};
use tx0_rule::{Context, Rule};

use super::info;

/// `array(1, 2)` is the long form of `[1, 2]`. The short form is shorter and matches how
/// arrays are destructured; the fix rewrites the brackets.
pub(crate) struct LongArraySyntax(RuleInfo);

impl LongArraySyntax {
    pub(crate) fn new() -> Self {
        Self(info(
            "long-array-syntax",
            Tier::Strict,
            Level::Note,
            &["style"],
            "an array is written with `array(...)` instead of `[...]`",
        ))
    }
}

impl Rule for LongArraySyntax {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for array in cx.nodes_of(ARRAY_EXPR) {
            let tokens: Vec<_> = array.child_tokens().collect();
            let (Some(kw), Some(open), Some(close)) = (
                tokens.iter().find(|t| t.kind() == ARRAY_KW),
                tokens.iter().find(|t| t.kind() == L_PAREN),
                tokens.iter().rev().find(|t| t.kind() == R_PAREN),
            ) else {
                continue;
            };
            let (k, o, c) = (kw.text_range(), open.text_range(), close.text_range());
            found.push((
                array,
                vec![
                    Edit { span: Span::new(k.start, o.end), replacement: "[".to_owned() },
                    Edit { span: Span::new(c.start, c.end), replacement: "]".to_owned() },
                ],
            ));
        }
        for (node, edits) in found {
            cx.report(node, "this array uses the long syntax")
                .fix(Applicability::Safe, "use `[...]`", edits)
                .emit();
        }
    }
}
