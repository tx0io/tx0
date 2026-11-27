use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LITERAL, TEXT_BLOCK};

/// In a text block, quotes and line breaks are written as they are; that is its purpose.
/// `\"` and `\n` there make it read like the concatenation it replaced.
///
/// Reported is a text block with `\n`, or with `\"` that is not needed to keep three quotes
/// from closing the block.
pub(crate) struct NeedlessTextBlockEscape(RuleInfo);

impl NeedlessTextBlockEscape {
    pub(crate) fn new() -> Self {
        Self(info(
            "needless-text-block-escape",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a text block escapes a quote or a line break that it could hold as is",
        ))
    }
}

impl Default for NeedlessTextBlockEscape {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NeedlessTextBlockEscape {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == TEXT_BLOCK) else { continue };
            let text = token.text();
            if text.contains(&b'\\') && needless_escape(text) {
                found.push(literal);
            }
        }
        for literal in found {
            cx.report(literal, "this text block escapes a quote or line break it could hold as is").emit();
        }
    }
}

/// Whether a text block has `\n`, or `\"` that is not part of a run of three quotes.
fn needless_escape(text: &[u8]) -> bool {
    let inner = &text[3..text.len().saturating_sub(3).max(3)];
    let mut i = 0;
    while i + 1 < inner.len() {
        if inner[i] != b'\\' {
            i += 1;
            continue;
        }
        match inner[i + 1] {
            b'n' => return true,
            b'"' => {
                let before = inner[..i].ends_with(b"\"\"");
                let after = inner[i + 2..].starts_with(b"\"\"");
                if !before && !after && !inner[..i].ends_with(b"\"") {
                    return true;
                }
            }
            _ => {}
        }
        i += 2;
    }
    false
}
