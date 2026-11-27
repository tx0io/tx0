use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LABELED_STMT, SWITCH_GROUP};

/// `defualt:` and `ONE:` in a `switch` are not cases but labels of the statement after
/// them, which compile without complaint. The code under them then runs only by falling
/// through from the case before.
///
/// Reported is a labeled statement directly in a group of a `switch`.
pub(crate) struct LabelInSwitch(RuleInfo);

impl LabelInSwitch {
    pub(crate) fn new() -> Self {
        Self(info(
            "label-in-switch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a statement label stands among the cases of a `switch`, often a misspelled `default` or a `case` without its keyword",
        ))
    }
}

impl Default for LabelInSwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LabelInSwitch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(LABELED_STMT) {
            if stmt.parent().is_some_and(|p| p.kind() == SWITCH_GROUP) {
                found.push(stmt);
            }
        }
        for stmt in found {
            let Some(label) = stmt.first_child() else { continue };
            let name = String::from_utf8_lossy(label.text()).into_owned();
            cx.report(label, format!("`{name}:` is a label here, not a case")).emit();
        }
    }
}
