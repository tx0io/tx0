use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, LITERAL, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::{guess, qualified};
use crate::scope::Scopes;
use crate::syntax::{one_line, unparen};

/// `os.environ["WORKERS"] = 4`: environment variables hold strings, and `os.environ`
/// raises `TypeError: str expected, not int` for anything else. `str(4)`, or `"4"`, is
/// what the variable can hold.
///
/// Reported are number, `True`, `False` and `None` literals assigned to an item of
/// `os.environ`.
pub(crate) struct NonStringEnvironValue(RuleInfo);

impl NonStringEnvironValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "non-string-environ-value",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value other than a string is assigned to `os.environ`",
        ))
    }
}

impl Default for NonStringEnvironValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NonStringEnvironValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let Some((target, value)) = crate::syntax::two_children(stmt) else { continue };
            if target.kind() != SUBSCRIPT_EXPR || unparen(value).kind() != LITERAL {
                continue;
            }
            let Some(mapping) = target.first_child() else { continue };
            if guess(cx, mapping).is_none_or(|g| g != "os.environ") {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if qualified(scopes, mapping).as_deref() != Some("os.environ") {
                continue;
            }
            let shown = one_line(cx, value);
            cx.report(
                value,
                format!("`os.environ` only holds strings, so assigning `{shown}` raises `TypeError`"),
            )
            .emit();
        }
    }
}
