use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::info_with;
use tx0_java::kind::{CATCH_CLAUSE, ELSE_KW, FINALLY_CLAUSE, IF_STMT, R_BRACE};

use super::layout::{previous_real, token_starts_line};

/// `} else {` and `}\nelse {` are both common; mixing them makes the shape of the code
/// harder to scan.
///
/// With the parameter `style` set to `same-line`, the default, an `else`, `catch` or
/// `finally` that follows a closing brace stands on the line of that brace; with
/// `next-line`, it starts the next line.
pub(crate) struct KeywordAfterBrace(RuleInfo);

impl KeywordAfterBrace {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "keyword-after-brace",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `else`, `catch` or `finally` is not placed after a closing brace the way the configured style puts it",
            &[(
                "style",
                ParamValue::String("same-line".to_owned()),
                "where `else`, `catch` and `finally` go after `}`: `same-line` or `next-line`",
            )],
        ))
    }
}

impl Default for KeywordAfterBrace {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeywordAfterBrace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let next_line = match cx.string("style") {
            "same-line" => false,
            "next-line" => true,
            _ => return,
        };
        let mut keywords = Vec::new();
        keywords.extend(cx.nodes_of(IF_STMT).filter_map(|s| s.child_token(ELSE_KW)));
        keywords.extend(cx.nodes_of(CATCH_CLAUSE).filter_map(tx0_syntax::SyntaxNode::first_token));
        keywords.extend(cx.nodes_of(FINALLY_CLAUSE).filter_map(tx0_syntax::SyntaxNode::first_token));
        keywords.sort_by_key(|t| t.id());
        for keyword in keywords {
            if previous_real(keyword).is_none_or(|t| t.kind() != R_BRACE) {
                continue;
            }
            if token_starts_line(keyword) == next_line {
                continue;
            }
            let word = String::from_utf8_lossy(keyword.text()).into_owned();
            let message = if next_line {
                format!("this `{word}` shares the line of the closing brace before it")
            } else {
                format!("this `{word}` starts a new line instead of following the closing brace")
            };
            super::facts::report_token(cx, keyword, message);
        }
    }
}
