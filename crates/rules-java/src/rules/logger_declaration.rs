use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, ENUM_DECL, FIELD_DECL, FINAL_KW, PRIVATE_KW, STATIC_KW};

use crate::decl;

/// A logger belongs to its class: one instance, not visible outside, never replaced.
/// Without `static` each object looks up its own; without `final` it can be swapped; when
/// it is not private, other classes log under this class's name.
///
/// Reported is a field of a type named `Logger` in a class or enum that lacks one of
/// `private`, `static` and `final`.
pub(crate) struct LoggerDeclaration(RuleInfo);

impl LoggerDeclaration {
    pub(crate) fn new() -> Self {
        Self(info(
            "logger-declaration",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a logger field is not `private static final`, so it is shared, replaced or created per instance where one per class is meant",
        ))
    }
}

impl Default for LoggerDeclaration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoggerDeclaration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for field in cx.nodes_of(FIELD_DECL) {
            if !decl::owner_type(field).is_some_and(|o| o.kind() == CLASS_DECL || o.kind() == ENUM_DECL) {
                continue;
            }
            let logger = crate::scope::type_child(field).and_then(decl::simple_name) == Some(b"Logger");
            if !logger {
                continue;
            }
            let ok = [PRIVATE_KW, STATIC_KW, FINAL_KW].iter().all(|k| decl::has_modifier(field, *k));
            if !ok {
                found.push(field);
            }
        }
        for field in found {
            cx.report(field, "this logger is not private static final").emit();
        }
    }
}
