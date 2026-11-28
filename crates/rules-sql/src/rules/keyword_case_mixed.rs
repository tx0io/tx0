use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    AND_KW, BY_KW, CREATE_KW, DELETE_KW, FROM_KW, GROUP_KW, INSERT_KW, INTO_KW, JOIN_KW, ORDER_KW, SELECT_KW,
    SET_KW, TABLE_KW, UPDATE_KW, VALUES_KW, WHERE_KW,
};
use tx0_syntax::TokenId;

use super::info;

/// A file that writes keywords such as `SELECT` and `FROM` sometimes in upper and sometimes
/// in lower case reads unevenly. The case the file uses most is taken as its style.
pub(crate) struct KeywordCaseMixed(RuleInfo);

impl KeywordCaseMixed {
    pub(crate) fn new() -> Self {
        Self(info(
            "keyword-case-mixed",
            Tier::Strict,
            Level::Note,
            &["style"],
            "keywords are written in both upper and lower case in one file",
        ))
    }
}

impl Default for KeywordCaseMixed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeywordCaseMixed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const KEYWORDS: [tx0_syntax::SyntaxKind; 16] = [
            SELECT_KW, FROM_KW, WHERE_KW, INSERT_KW, UPDATE_KW, DELETE_KW, INTO_KW, VALUES_KW, SET_KW,
            JOIN_KW, AND_KW, GROUP_KW, ORDER_KW, BY_KW, CREATE_KW, TABLE_KW,
        ];
        let tree = cx.tree();
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        let mut upper = Vec::new();
        let mut lower = Vec::new();
        for id in 0..count {
            let token = tree.token(TokenId(id));
            if !KEYWORDS.contains(&token.kind()) {
                continue;
            }
            let text = token.text();
            if text.iter().all(u8::is_ascii_uppercase) {
                upper.push(token);
            } else if text.iter().all(u8::is_ascii_lowercase) {
                lower.push(token);
            }
        }
        let minority = if upper.len() >= lower.len() { &lower } else { &upper };
        let style = if upper.len() >= lower.len() { "upper" } else { "lower" };
        if let Some(first) = minority.first() {
            let range = first.text_range();
            let message =
                format!("{} keywords differ from the file's {style} case, the first here", minority.len());
            cx.report_span(Span::new(range.start, range.end), String::new(), message).emit();
        }
    }
}
