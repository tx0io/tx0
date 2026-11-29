use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_TYPE, METHOD_DECL, NEW_EXPR, RETURN_STMT, STATIC_KW};

use crate::decl;
use crate::syntax::unparen;

/// A static `getInstance()` reads as the accessor of a single shared instance. One that
/// returns `new Config()` every time hands each caller its own copy, so state set through
/// one is missing in the others, and the cost of creating it is paid on every call.
///
/// Reported is a static `getInstance()` without parameters whose body only returns a new
/// instance of its own class.
pub(crate) struct FreshGetInstance(RuleInfo);

impl FreshGetInstance {
    pub(crate) fn new() -> Self {
        Self(info(
            "fresh-get-instance",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a static getInstance() creates a new object on every call",
        ))
    }
}

impl Default for FreshGetInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FreshGetInstance {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if !decl::is_method(method, "getInstance", 0) || !decl::has_modifier(method, STATIC_KW) {
                continue;
            }
            let Some(class) = decl::owner_type(method) else { continue };
            let Some(body) = decl::body(method) else { continue };
            let statements: Vec<_> = body.children().collect();
            let [stmt] = statements.as_slice() else { continue };
            if stmt.kind() != RETURN_STMT {
                continue;
            }
            let Some(new) = stmt.first_child().map(unparen).filter(|n| n.kind() == NEW_EXPR) else {
                continue;
            };
            let own = new.child(CLASS_TYPE).and_then(decl::simple_name) == decl::name(class);
            if own && new.child(tx0_java::kind::CLASS_BODY).is_none() {
                found.push((new, "`getInstance()` creates a new object on every call"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
