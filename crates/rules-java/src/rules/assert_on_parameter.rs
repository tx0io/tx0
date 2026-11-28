use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ASSERT_STMT, CONSTRUCTOR_DECL, METHOD_DECL, NAME_REF, PUBLIC_KW};

use crate::scope::{Scopes, VarKind};

/// `assert` statements run only when assertions are enabled, which production JVMs rarely
/// do. A check of what callers pass to a public method then never happens; an explicit
/// `if` with an exception, or `Objects.requireNonNull`, always does.
///
/// Reported is an `assert` in a public method or constructor whose condition reads one of
/// its parameters.
pub(crate) struct AssertOnParameter(RuleInfo);

impl AssertOnParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-on-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a public method checks its parameters with `assert`, which is off unless the JVM runs with `-ea`",
        ))
    }
}

impl Default for AssertOnParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertOnParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for stmt in cx.nodes_of(ASSERT_STMT) {
            let Some(method) = crate::syntax::enclosing(stmt)
                .find(|a| a.kind() == METHOD_DECL || a.kind() == CONSTRUCTOR_DECL)
            else {
                continue;
            };
            if !crate::decl::has_modifier(method, PUBLIC_KW) {
                continue;
            }
            let Some(condition) = stmt.first_child() else { continue };
            let reads = condition.descendants().filter(|d| d.kind() == NAME_REF).any(|n| {
                scopes
                    .variable_of(n)
                    .is_some_and(|v| v.kind == VarKind::Parameter && v.node.ancestors().any(|a| a == method))
            });
            if reads {
                found.push(stmt);
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(
                cx,
                keyword,
                "this check of a parameter runs only with assertions enabled",
            );
        }
    }
}
