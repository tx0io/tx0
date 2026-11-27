use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info;

/// Code left in comments is not run, not tested and not updated when the code around it
/// changes; version control keeps old code better. A comment counts as code when its text
/// parses as a Python statement and looks like one: it contains `=`, a call, `return`,
/// `import`, `def`, `class` or a block keyword followed by its colon. Comments that read as
/// prose, pragmas such as `type:` and `noqa`, and shebangs are left alone. A run of comment
/// lines is reported once, at its first line of code.
pub(crate) struct DisabledCodeComment(RuleInfo);

impl DisabledCodeComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "disabled-code-comment",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "a comment holds code that was switched off",
        ))
    }
}

impl Default for DisabledCodeComment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DisabledCodeComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let text = cx.text();
        // Whether the lines since the last comment holding code were all comments or blank.
        let mut in_run = false;
        let mut offset = 0usize;
        let mut found = Vec::new();
        for line in text.split_inclusive('\n') {
            let start = offset;
            offset += line.len();
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !trimmed.starts_with('#') {
                in_run = false;
                continue;
            }
            let body = trimmed.trim_start_matches('#').trim();
            // A comment after the code in the comment is not part of it.
            let body = body.split_once("  #").map_or(body, |(code, _)| code).trim_end();
            if !looks_like_code(body) {
                continue;
            }
            let column = line.len() - line.trim_start().len();
            let (Ok(from), Ok(to)) =
                (u32::try_from(start + column), u32::try_from(start + line.trim_end().len()))
            else {
                continue;
            };
            // A line that looks like a comment inside a multi-line string is part of the string.
            let token = tree.token_at_offset(from);
            if token.text_range().start <= from && from < token.text_range().end {
                continue;
            }
            if !in_run {
                found.push(Span::new(from, to));
            }
            in_run = true;
        }
        for span in found {
            cx.report_span(span, String::new(), "this comment holds code that does not run").emit();
        }
    }
}

/// Whether the text of a comment parses as Python and has a shape that prose rarely has.
fn looks_like_code(body: &str) -> bool {
    if body.len() < 4
        || body.starts_with('!')
        || body.contains("noqa")
        || body.starts_with("type:")
        || body.starts_with("pragma")
        || body.starts_with("pylint")
        || body.starts_with("fmt:")
    {
        return false;
    }
    let first = body.split_whitespace().next().unwrap_or("");
    let keyword_start = ["return", "import", "from", "def", "class", "raise", "del", "yield", "assert"]
        .contains(&first)
        && body.len() > first.len();
    let block =
        ["if", "for", "while", "with", "try:", "else:", "elif", "except"].iter().any(|k| body.starts_with(k))
            && body.ends_with(':');
    let assignment = body.contains(" = ") || body.contains("+=");
    let call = body.ends_with(')') && body.contains('(') && !body.contains(' ')
        || (body.ends_with(')') && first.contains('('));
    if !(keyword_start || block || assignment || call) {
        return false;
    }
    // Prose with these shapes still reads as words: sentences end in a period and have
    // several words without operators.
    if body.ends_with('.') || body.ends_with('?') || body.contains(": ") && !block && !body.contains('{') {
        return false;
    }
    let source = if block { format!("{body}\n    pass\n") } else { format!("{body}\n") };
    let tree = tx0_python::parse(source.as_bytes());
    tree.errors().is_empty()
}
