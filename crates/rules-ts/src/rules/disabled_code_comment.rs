use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{comments, info};

/// Code switched off by turning it into comments stays in the file without being compiled,
/// tested or kept up to date. Version control keeps old code; the comment only leaves a
/// reader to wonder whether it should come back.
///
/// A `//` comment is reported when it reads as a statement: it ends with `;`, `{` or `}`
/// and contains a call, an assignment or a keyword that starts a statement, or it is a
/// lone closing brace. Prose rarely has that shape. Block comments, which also hold
/// documentation with code examples, are left alone, and so are comments with a lint or
/// compiler directive.
pub(crate) struct DisabledCodeComment(RuleInfo);

impl DisabledCodeComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "disabled-code-comment",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a comment holds code that was switched off",
        ))
    }
}

impl Default for DisabledCodeComment {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether the text of a line comment reads as a statement.
fn reads_as_code(body: &str) -> bool {
    // A comment on the commented code, as in `// f(); // old call`, does not count.
    let body = body.split(" // ").next().unwrap_or(body).trim_end();
    if body.is_empty() || body.contains("eslint") || body.contains("@ts-") || body.contains("prettier-ignore")
    {
        return false;
    }
    if body == "}" || body == "});" || body == "};" {
        return true;
    }
    let ends = body.ends_with(';') || body.ends_with('{') || body.ends_with('}');
    if !ends {
        return false;
    }
    let keyword = [
        "const ", "let ", "var ", "return ", "if (", "for (", "while (", "import ", "export ", "await ",
        "throw ",
    ]
    .iter()
    .any(|k| body.starts_with(k));
    let call = body.contains('(') && body.contains(')') && !body.contains(". ");
    let assignment = body.contains(" = ") && !body.contains(". ");
    keyword || call || assignment
}

impl Rule for DisabledCodeComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for comment in comments::all(cx) {
            if !comment.text.starts_with("//") || comment.text.starts_with("///") {
                continue;
            }
            if reads_as_code(comments::body(comment.text)) {
                cx.report_span(
                    comment.span,
                    crate::symbol(comment.next),
                    "this comment holds code that was switched off",
                )
                .emit();
            }
        }
    }
}
