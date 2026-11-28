use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{BREAK_STMT, CONTINUE_STMT, LABELED_STMT, NAME, NAME_TOKENS};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// A label that no `break` or `continue` names does nothing, and suggests a jump that is
/// not there. The fix removes it.
pub(crate) struct UnusedLabel(RuleInfo);

impl UnusedLabel {
    pub(crate) fn new() -> Self {
        Self(info(
            "label-never-targeted",
            Tier::Default,
            Level::Warning,
            &["smell"],
            "a statement label is never the target of a `break` or `continue`",
        ))
    }
}

impl Default for UnusedLabel {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedLabel {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LABELED_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(LABELED_STMT) {
            let Some(label) = stmt.child(NAME) else { continue };
            let Some(body) = stmt.children().last().filter(|b| *b != label) else { continue };
            let used = body
                .descendants()
                .filter(|d| d.kind() == BREAK_STMT || d.kind() == CONTINUE_STMT)
                .any(|jump| {
                    jump.child_tokens().any(|t| NAME_TOKENS.contains(t.kind()) && t.text() == label.text())
                });
            if !used {
                found.push((stmt, label, body));
            }
        }
        for (stmt, label, body) in found {
            let name = String::from_utf8_lossy(label.text()).into_owned();
            let edit = Edit {
                span: Span::new(stmt.text_range().start, body.text_range().start),
                replacement: String::new(),
            };
            let has_comment = body.first_token().is_some_and(|t| {
                t.leading_trivia().any(|p| matches!(p.class(), tx0_syntax::TriviaClass::Comment))
            });
            let report = cx.report(label, format!("the label `{name}` is never used"));
            if has_comment {
                report.emit();
            } else {
                report.fix(Applicability::Safe, "remove the label", vec![edit]).emit();
            }
        }
    }
}
