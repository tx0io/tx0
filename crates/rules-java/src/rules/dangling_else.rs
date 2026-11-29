use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{ELSE_KW, IF_STMT};

/// In `if (a) if (b) x(); else y();` the `else` belongs to the inner `if`, as the language
/// specification says: `y()` runs when `a` holds and `b` does not. Written over several
/// lines and indented under the outer `if`, it reads the other way.
///
/// Reported is an `if` without braces whose single statement is another `if` with an
/// `else`, when the outer one has no `else`.
pub(crate) struct DanglingElse(RuleInfo);

impl DanglingElse {
    pub(crate) fn new() -> Self {
        Self(info(
            "dangling-else",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an else after two nested ifs without braces belongs to the inner if, whatever the indentation says",
        ))
    }
}

impl Default for DanglingElse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DanglingElse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.child_token(ELSE_KW).is_some() {
                continue;
            }
            let Some(inner) = stmt.children().nth(1).filter(|c| c.kind() == IF_STMT) else { continue };
            if let Some(token) = inner.child_token(ELSE_KW) {
                found.push(token);
            }
        }
        for keyword in found {
            super::facts::report_token(
                cx,
                keyword,
                "this `else` belongs to the inner `if`; braces would show which is meant",
            );
        }
    }
}
