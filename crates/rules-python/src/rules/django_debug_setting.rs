use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, LIST_EXPR, LITERAL, MODULE, NAME, STRING_LIT, TRUE_KW, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use crate::syntax::string_value;

use super::info;

/// With `DEBUG = True` Django answers errors with pages that show source code, settings and
/// local variables, which must not reach users of a deployed site. `ALLOWED_HOSTS = ["*"]`
/// accepts requests for any host name, which opens the door to cache poisoning and password
/// reset links that point elsewhere. Checked are module-level assignments in files named
/// `settings.py` or in a `settings` package, except files whose name says they are for
/// development, local use or tests.
pub(crate) struct DjangoDebugSetting(RuleInfo);

impl DjangoDebugSetting {
    pub(crate) fn new() -> Self {
        Self(info(
            "django-debug-setting",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-489"],
            "a Django settings module turns `DEBUG` on, or allows every host name",
        ))
    }
}

impl Default for DjangoDebugSetting {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DjangoDebugSetting {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path();
        let file = path.rsplit('/').next().unwrap_or("");
        let settings = file == "settings.py" || path.split('/').rev().nth(1) == Some("settings");
        let local = ["dev", "local", "test"].iter().any(|w| file.contains(w));
        if !settings || local {
            return;
        }
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            if stmt.parent().is_none_or(|p| p.kind() != MODULE) {
                continue;
            }
            let parts: Vec<_> = stmt.children().collect();
            let [target, value] = parts.as_slice() else { continue };
            if target.kind() != NAME {
                continue;
            }
            let star = |v: tx0_syntax::SyntaxNode<'_>| {
                v.kind() == STRING_LIT && string_value(v).is_some_and(|s| s.value == b"*")
            };
            if target.text() == b"DEBUG"
                && value.kind() == LITERAL
                && value.first_token().is_some_and(|t| t.kind() == TRUE_KW)
            {
                cx.report(stmt, "`DEBUG = True` shows source code and settings on error pages").emit();
            } else if target.text() == b"ALLOWED_HOSTS"
                && (value.kind() == LIST_EXPR || value.kind() == TUPLE_EXPR)
                && value.children().any(star)
            {
                cx.report(stmt, "`ALLOWED_HOSTS` accepts every host name").emit();
            }
        }
    }
}
