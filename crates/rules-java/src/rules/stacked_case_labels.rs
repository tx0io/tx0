use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{DEFAULT_KW, SWITCH_GROUP, SWITCH_LABEL};

/// `case A: case B: run();` lets the first label fall through to the second. Since Java
/// 14, `case A, B:` lists the values in one label and nothing falls through.
///
/// Reported is a `case` label with values and no statements that is followed by another
/// label.
///
/// Not reported where the build file names a Java before 14.
pub(crate) struct StackedCaseLabels(RuleInfo);

impl StackedCaseLabels {
    pub(crate) fn new() -> Self {
        Self(info(
            "stacked-case-labels",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`case` labels without statements are stacked on top of each other, where one label can list all the values",
        ))
    }
}

impl Default for StackedCaseLabels {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StackedCaseLabels {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 14) {
            return;
        }
        let mut found = Vec::new();
        for group in cx.nodes_of(SWITCH_GROUP) {
            let mut children = group.children();
            let Some(label) = children.next().filter(|l| l.kind() == SWITCH_LABEL) else { continue };
            if children.next().is_some()
                || label.child_token(DEFAULT_KW).is_some()
                || label.first_child().is_none()
            {
                continue;
            }
            let next = group.next_sibling();
            let next_label =
                next.and_then(tx0_syntax::SyntaxNode::first_child).filter(|l| l.kind() == SWITCH_LABEL);
            if next.is_some_and(|n| n.kind() == SWITCH_GROUP)
                && next_label.is_some_and(|l| l.child_token(DEFAULT_KW).is_none())
            {
                found.push(label);
            }
        }
        for label in found {
            cx.report(label, "this label falls through to the next one; one label can list both").emit();
        }
    }
}
