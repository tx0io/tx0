use tx0_config::{RuleInfo, Tier};
use tx0_php::kind::{CLASS_BODY, METHOD_DECL};
use tx0_rule::{Context, Rule};

use super::info_with;
use crate::syntax::{CLASSES, declared_name};

/// A class with many methods usually has several responsibilities that belong in
/// separate classes. The maximum is the parameter `max`, 30 by default.
pub(crate) struct MethodCount(RuleInfo);

impl MethodCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "method-count",
            Tier::Strict,
            &["maintainability"],
            "a class has more methods than the configured maximum",
            &[("max", 30, "the most methods a class may have")],
        ))
    }
}

impl Rule for MethodCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let mut found = Vec::new();
        for kind in CLASSES {
            for class in cx.nodes_of(kind) {
                let Some(body) = class.child(CLASS_BODY) else { continue };
                let methods = body.children().filter(|m| m.kind() == METHOD_DECL).count();
                if i64::try_from(methods).unwrap_or(i64::MAX) > max {
                    let at = declared_name(class).unwrap_or(class);
                    found.push((at, methods));
                }
            }
        }
        for (at, methods) in found {
            cx.report(at, format!("this class has {methods} methods, more than {max}"))
                .note("split it into classes that each have one responsibility")
                .emit();
        }
    }
}
