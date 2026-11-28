use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::TriviaClass;

use super::info;

/// `// @ts-ignore` silences whatever error the next line has, now or after later changes,
/// and `// @ts-nocheck` switches type checking off for the whole file. Both hide mistakes
/// that the compiler would report. `// @ts-expect-error` silences one expected error and
/// complains when the error goes away, so it does not outlive its reason.
///
/// Reported are comments that start with `@ts-ignore` or `@ts-nocheck`.
pub(crate) struct TsIgnoreComment(RuleInfo);

impl TsIgnoreComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "ts-ignore-comment",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `@ts-ignore` or `@ts-nocheck` comment hides compiler errors without naming one",
        ))
    }
}

impl Default for TsIgnoreComment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TsIgnoreComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.text(&["@ts-"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("@ts-") {
            return;
        }
        let tree = cx.tree();
        let mut found = Vec::new();
        for piece in tree.root().tokens().flat_map(|t| t.leading_trivia().map(move |p| (t, p))) {
            let (token, piece) = piece;
            if piece.class() == TriviaClass::Whitespace {
                continue;
            }
            let text = String::from_utf8_lossy(piece.text());
            let body = text.trim_start_matches(['/', '*', ' ', '\t']);
            let directive = if body.starts_with("@ts-ignore") {
                "@ts-ignore"
            } else if body.starts_with("@ts-nocheck") {
                "@ts-nocheck"
            } else {
                continue;
            };
            let range = piece.text_range();
            found.push((Span::new(range.start, range.end), crate::symbol(token.parent()), directive));
        }
        for (span, symbol, directive) in found {
            let message = if directive == "@ts-ignore" {
                "`@ts-ignore` hides any error on the next line; `@ts-expect-error` names that one is expected"
            } else {
                "`@ts-nocheck` turns off type checking for the whole file"
            };
            cx.report_span(span, symbol, message).emit();
        }
    }
}
