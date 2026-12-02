use tx0_c::kind::{FLOAT_LITERAL, INT_LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;

/// `10l`: the lowercase suffix `l` looks like the digit `1`, so `10l` reads as `101`. The
/// suffix means the same in capitals, `10L`, and the fix writes it so.
pub(crate) struct LowercaseLongSuffix(RuleInfo);

impl LowercaseLongSuffix {
    pub(crate) fn new() -> Self {
        Self(info(
            "lowercase-long-suffix",
            Tier::All,
            Level::Warning,
            &["style"],
            "a literal has the suffix `l`, which looks like the digit `1`",
        ))
    }
}

impl Default for LowercaseLongSuffix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LowercaseLongSuffix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let literals =
            (0u32..).zip(tree.tokens()).filter(|(_, t)| t.kind == INT_LITERAL || t.kind == FLOAT_LITERAL);
        for (id, _) in literals {
            let token = tree.token(tx0_syntax::TokenId(id));
            let text = token.text();
            let suffix_chars: &[u8] = match token.kind() {
                k if k == INT_LITERAL => b"uUlL",
                k if k == FLOAT_LITERAL => b"fFlL",
                _ => continue,
            };
            let digits = text.iter().rposition(|b| !suffix_chars.contains(b)).map_or(0, |p| p + 1);
            let suffix = &text[digits..];
            if !suffix.contains(&b'l') || token.parent().kind() == tx0_syntax::SyntaxKind::ERROR {
                continue;
            }
            // `in##71l` pastes an identifier; `71l` is no number there.
            let before = cx.text()[..token.text_range().start as usize].trim_end();
            if before.ends_with("##") {
                continue;
            }
            let fixed: String = suffix.iter().map(|&b| if b == b'l' { 'L' } else { char::from(b) }).collect();
            let literal = String::from_utf8_lossy(text).into_owned();
            let start = token.text_range().start + u32::try_from(digits).unwrap_or(0);
            let range = token.text_range();
            let symbol = crate::symbol(token.parent());
            cx.report_span(
                Span::new(range.start, range.end),
                symbol,
                format!("the suffix of `{literal}` is easily read as a digit"),
            )
            .note("the suffix `L` means the same as `l`")
            .fix(
                Applicability::Safe,
                format!("write the suffix as `{fixed}`"),
                vec![Edit { span: Span::new(start, token.text_range().end), replacement: fixed.clone() }],
            )
            .emit();
        }
    }
}
