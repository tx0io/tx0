use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::info_with;
use tx0_java::kind::{CONSTRUCTOR_DECL, EXPR_STMT, SUPER_KW, THIS_KW};

use super::support::limit;
use crate::syntax::Call;

/// Since Java 25, statements may come before `super(...)` or `this(...)`, to check or
/// prepare arguments. Much code there runs on an object not yet built, where it cannot use
/// `this`; a static helper method makes it testable and keeps the constructor short.
///
/// Reported is an explicit constructor call preceded by more statements than the parameter
/// `max`, 3 by default.
pub(crate) struct LogicBeforeSuperCall(RuleInfo);

impl LogicBeforeSuperCall {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "logic-before-super-call",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a constructor runs more statements before its `super(...)` or `this(...)` call than the limit",
            &[(
                "max",
                ParamValue::Integer(3),
                "the most statements a constructor may run before calling super or this",
            )],
        ))
    }
}

impl Default for LogicBeforeSuperCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LogicBeforeSuperCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let mut found = Vec::new();
        for ctor in cx.nodes_of(CONSTRUCTOR_DECL) {
            let Some(body) = crate::decl::body(ctor) else { continue };
            for (before, stmt) in body.children().enumerate() {
                let explicit = stmt.kind() == EXPR_STMT
                    && stmt
                        .first_child()
                        .and_then(Call::of)
                        .is_some_and(|c| c.name.kind() == SUPER_KW || c.name.kind() == THIS_KW);
                if explicit {
                    if before > max {
                        found.push(stmt);
                    }
                    break;
                }
            }
        }
        for stmt in found {
            cx.report(stmt, format!("more than {max} statements run before this constructor call")).emit();
        }
    }
}
