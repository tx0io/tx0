use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{SWITCH_GROUP, SWITCH_LABEL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::completes;

/// A case of a `switch` whose statements can run to their end goes on into the next case.
/// That is seldom meant, and when it is, a reader cannot tell without a comment.
///
/// A case is reported when it has statements, the next case follows it, and its statements
/// certainly can complete normally: none of them is a `break`, `return`, `throw`,
/// `continue` or `yield`, or a statement that always ends in one. Cases with a comment
/// before the next label that says so, such as `// falls through`, are left alone, and so are cases
/// whose end depends on statements this rule does not follow, such as a nested `switch`.
pub(crate) struct SwitchFallthrough(RuleInfo);

impl SwitchFallthrough {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-fallthrough",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a case of a `switch` runs on into the next case without a comment",
        ))
    }
}

impl Default for SwitchFallthrough {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchFallthrough {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for group in cx.nodes_of(SWITCH_GROUP) {
            let Some(next) = group.next_sibling().filter(|n| n.kind() == SWITCH_GROUP) else { continue };
            let statements: Vec<_> = group.children().filter(|c| c.kind() != SWITCH_LABEL).collect();
            if statements.is_empty() {
                continue;
            }
            let all_complete = statements.iter().all(|s| completes(*s) == Some(true));
            let commented = next.first_token().is_some_and(|t| {
                t.leading_trivia().any(|p| {
                    let text = String::from_utf8_lossy(p.text()).to_ascii_lowercase();
                    matches!(p.class(), tx0_syntax::TriviaClass::Comment)
                        && (text.contains("fall") || text.contains("no break"))
                })
            });
            if all_complete && !commented {
                found.push(next);
            }
        }
        for next in found {
            let label = next.child(SWITCH_LABEL).unwrap_or(next);
            cx.report(label, "the case before this one runs on into it").emit();
        }
    }
}
