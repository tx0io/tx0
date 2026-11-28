use tx0_c::kind::{AMP, ASSIGN_EXPR, EQ, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::{array_length, function_of, name_of};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::unparen;

/// `current = &frame;` with a global `current` and a local `frame`: when the function
/// returns, the global points to stack memory that the next calls reuse.
///
/// The target must be a variable declared outside any function, the value the address of,
/// or a local array of, the function the assignment is in, without `static`.
pub(crate) struct LocalAddressInGlobal(RuleInfo);

impl LocalAddressInGlobal {
    pub(crate) fn new() -> Self {
        Self(info(
            "local-address-in-global",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-562"],
            "the address of a local variable is stored in a global variable, where it outlives the variable",
        ))
    }
}

impl Default for LocalAddressInGlobal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocalAddressInGlobal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            if assign.child_token(EQ).is_none() {
                continue;
            }
            let Some(target) = assign.first_child().and_then(|t| scopes.decl_of(t)) else { continue };
            if target.kind != DeclKind::Global || !target.certain() {
                continue;
            }
            let Some(value) = assign.children().nth(1).map(unparen) else { continue };
            let local = if value.kind() == PREFIX_EXPR && value.child_token(AMP).is_some() {
                value.first_child().and_then(|o| scopes.decl_of(o))
            } else {
                scopes.decl_of(value).filter(|d| array_length(d).is_some())
            };
            let Some(local) = local else { continue };
            if local.kind != DeclKind::Local
                || !local.certain()
                || function_of(local.node) != function_of(assign)
            {
                continue;
            }
            if !as_written(&scopes, assign) {
                continue;
            }
            let global = name_of(target.name);
            let name = name_of(local.name);
            cx.report(assign, format!("the global `{global}` keeps the address of the local `{name}`"))
                .note("the local variable is gone when the function returns")
                .emit();
        }
    }
}
