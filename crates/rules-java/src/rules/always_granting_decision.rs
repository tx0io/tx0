use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_DECL, NAME, RETURN_STMT};

use crate::decl;
use crate::syntax::unparen;

/// A voter whose `vote` only returns `ACCESS_GRANTED`, or a permission evaluator whose
/// `hasPermission` only returns `true`, approves every request it sees. It is usually a
/// placeholder that was never finished.
///
/// Reported is such a method in a class that implements `AccessDecisionVoter` or
/// `PermissionEvaluator`, when it has at least one `return` and all of them grant.
pub(crate) struct AlwaysGrantingDecision(RuleInfo);

impl AlwaysGrantingDecision {
    pub(crate) fn new() -> Self {
        Self(info(
            "always-granting-decision",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-285"],
            "an access decision in Spring Security grants every request, whatever it is asked about",
        ))
    }
}

impl Default for AlwaysGrantingDecision {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AlwaysGrantingDecision {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let voter = decl::has_supertype(class, "AccessDecisionVoter");
            let evaluator = decl::has_supertype(class, "PermissionEvaluator");
            if !voter && !evaluator {
                continue;
            }
            let wanted: &[u8] = if voter { b"vote" } else { b"hasPermission" };
            for method in
                decl::members(class).filter(|m| m.kind() == METHOD_DECL && decl::name(*m) == Some(wanted))
            {
                let returns: Vec<_> = method
                    .descendants()
                    .filter(|d| d.kind() == RETURN_STMT)
                    .filter_map(|r| r.first_child().map(unparen))
                    .collect();
                let grants = !returns.is_empty()
                    && returns.iter().all(|r| {
                        if voter { r.text().ends_with(b"ACCESS_GRANTED") } else { r.text() == b"true" }
                    });
                if grants {
                    found.push(method);
                }
            }
        }
        for method in found {
            cx.report(method.child(NAME).unwrap_or(method), "this decision grants every request").emit();
        }
    }
}
