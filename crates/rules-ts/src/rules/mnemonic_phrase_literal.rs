use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ASSIGN_EXPR, DECLARATOR, LITERAL, PROPERTY};

use super::info;
use crate::syntax::string_constant;

/// A recovery phrase of 12 to 24 words gives full control over the cryptocurrency wallet
/// derived from it. In the source it is visible to everyone with access to the code and
/// its history, and cannot be changed without moving the funds.
///
/// Reported are string literals of 12, 15, 18, 21 or 24 lower-case words of three to eight
/// letters assigned to a variable or property whose name mentions a mnemonic, seed,
/// phrase or recovery words.
pub(crate) struct MnemonicPhraseLiteral(RuleInfo);

impl MnemonicPhraseLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "mnemonic-phrase-literal",
            Tier::Default,
            Level::Error,
            &["security", "cwe-798"],
            "a wallet recovery phrase is written into the source",
        ))
    }
}

impl Default for MnemonicPhraseLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MnemonicPhraseLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !(text.contains("nemonic")
            || text.contains("eed")
            || text.contains("hrase")
            || text.contains("ecovery"))
        {
            return;
        }
        for literal in cx.nodes_of(LITERAL) {
            let Some(value) = string_constant(literal) else { continue };
            let words: Vec<&str> = value.split_ascii_whitespace().collect();
            if ![12, 15, 18, 21, 24].contains(&words.len())
                || !words
                    .iter()
                    .all(|w| (3..=8).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase()))
            {
                continue;
            }
            let Some(parent) = literal.parent() else { continue };
            let name = match parent.kind() {
                k if k == DECLARATOR || k == PROPERTY => parent
                    .first_child()
                    .map(tx0_syntax::SyntaxNode::text)
                    .or_else(|| parent.first_token().map(tx0_syntax::SyntaxToken::text)),
                k if k == ASSIGN_EXPR => parent
                    .first_child()
                    .and_then(tx0_syntax::SyntaxNode::last_token)
                    .map(tx0_syntax::SyntaxToken::text),
                _ => None,
            };
            let lower = name.map(|n| String::from_utf8_lossy(n).to_ascii_lowercase()).unwrap_or_default();
            if ["mnemonic", "seed", "phrase", "recovery", "words"].iter().any(|k| lower.contains(k)) {
                cx.report(literal, "this looks like a wallet recovery phrase written into the source").emit();
            }
        }
    }
}
