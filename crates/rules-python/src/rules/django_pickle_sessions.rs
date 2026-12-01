use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, MODULE, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::string_value;

/// `SESSION_SERIALIZER = "django.contrib.sessions.serializers.PickleSerializer"` stores
/// sessions as pickles. With the signed cookie backend, or whenever the secret key is
/// known, a client can send a session that unpickles into any object, which runs code on
/// the server (CWE-502). Django removed the serializer in version 5.0 for that reason;
/// the JSON serializer is the default.
///
/// Reported is a module-level assignment of `SESSION_SERIALIZER` to a string literal
/// naming a class `PickleSerializer`.
pub(crate) struct DjangoPickleSessions(RuleInfo);

impl DjangoPickleSessions {
    pub(crate) fn new() -> Self {
        Self(info(
            "django-pickle-sessions",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-502"],
            "sessions of Django are stored as pickles, which run code when a forged session is loaded",
        ))
    }
}

impl Default for DjangoPickleSessions {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DjangoPickleSessions {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT]).text(&["SESSION_SERIALIZER"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            if stmt.parent().is_none_or(|p| p.kind() != MODULE) {
                continue;
            }
            let parts: Vec<_> = stmt.children().collect();
            let [target, value] = parts.as_slice() else { continue };
            if target.kind() != NAME || target.text() != b"SESSION_SERIALIZER" {
                continue;
            }
            let Some(class) = string_value(*value) else { continue };
            if class.value.rsplit(|&c| c == b'.').next().is_none_or(|last| last != b"PickleSerializer") {
                continue;
            }
            cx.report(*value, "sessions are stored as pickles, so a forged session runs code on the server")
                .note("use the default `JSONSerializer`")
                .emit();
        }
    }
}
