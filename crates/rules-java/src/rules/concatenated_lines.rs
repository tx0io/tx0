use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{BINARY_EXPR, STRING_LITERAL};

use super::support::concat_operands;

/// `"select *\n" + "from t\n" + "where x\n"` is a block of text written as code. A text
/// block shows the lines as they are.
///
/// Reported is a concatenation of at least three string literals and nothing else, of
/// which at least two end in `\n`.
///
/// Not reported where the build file names a Java before 15.
pub(crate) struct ConcatenatedLines(RuleInfo);

impl ConcatenatedLines {
    pub(crate) fn new() -> Self {
        Self(info(
            "concatenated-lines",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "string literals that each end in a line break are joined with `+`, which a text block writes as the lines themselves",
        ))
    }
}

impl Default for ConcatenatedLines {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConcatenatedLines {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 15) {
            return;
        }
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            if expr
                .parent()
                .is_some_and(|p| p.kind() == BINARY_EXPR || p.kind() == tx0_java::kind::PAREN_EXPR)
            {
                continue;
            }
            let Some(op) = crate::syntax::operation(expr) else { continue };
            if op.operator != "+" {
                continue;
            }
            let operands = concat_operands(expr);
            if operands.len() < 3 {
                continue;
            }
            let mut lines = 0;
            let all_literals = operands.iter().all(|o| {
                let token = o
                    .first_token()
                    .filter(|t| o.kind() == tx0_java::kind::LITERAL && t.kind() == STRING_LITERAL);
                if let Some(t) = token {
                    lines += usize::from(t.text().ends_with(b"\\n\""));
                    true
                } else {
                    false
                }
            });
            if all_literals && lines >= 2 {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(expr, "these joined lines could be one text block").emit();
        }
    }
}
