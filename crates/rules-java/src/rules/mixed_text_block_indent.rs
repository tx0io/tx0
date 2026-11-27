use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LITERAL, TEXT_BLOCK};

/// Java strips from every line of a text block the indentation all its lines share,
/// counting characters: a tab and a space count the same. When some lines are indented with
/// tabs and others with spaces, the string keeps indentation the editor did not show, or
/// loses some it showed.
///
/// Reported is a text block where one line starts with a tab and another with a space.
pub(crate) struct MixedTextBlockIndent(RuleInfo);

impl MixedTextBlockIndent {
    pub(crate) fn new() -> Self {
        Self(info(
            "mixed-text-block-indent",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the lines of a text block are indented with tabs on some lines and spaces on others, so the indentation Java strips is not what it looks like",
        ))
    }
}

impl Default for MixedTextBlockIndent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MixedTextBlockIndent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == TEXT_BLOCK) else { continue };
            let text = token.text();
            if !text.contains(&b'\t') {
                continue;
            }
            let mut lines = text.split(|b| *b == b'\n').skip(1);
            let (mut tabs, mut spaces) = (false, false);
            for line in lines.by_ref() {
                if line.iter().all(|b| *b == b' ' || *b == b'\t')
                    && !line.is_empty()
                    && !line.ends_with(b"\"\"\"")
                {
                    continue;
                }
                match line.first() {
                    Some(b'\t') => tabs = true,
                    Some(b' ') => spaces = true,
                    _ => {}
                }
            }
            if tabs && spaces {
                found.push(literal);
            }
        }
        for literal in found {
            cx.report(literal, "this text block mixes tabs and spaces in its indentation").emit();
        }
    }
}
