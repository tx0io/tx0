use tx0_c::kind::{EQ, INIT_DECLARATOR, NAME_REF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::text;
use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `int count = count;`: a variable's scope starts at its declarator, so the initializer
/// reads the new variable, whose value is still indeterminate, and not one of the same
/// name further out. Some code writes it to quiet warnings about uninitialized use, which
/// hides real ones.
pub(crate) struct SelfInitialization(RuleInfo);

impl SelfInitialization {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-initialization",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-457"],
            "a variable is initialized with its own value, which is indeterminate at that point",
        ))
    }
}

impl Default for SelfInitialization {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfInitialization {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INIT_DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for init in cx.nodes_of(INIT_DECLARATOR) {
            if init.child_token(EQ).is_none() {
                continue;
            }
            let Some(value) = init.children().last().map(unparen) else { continue };
            if value.kind() != NAME_REF {
                continue;
            }
            let Some(decl) = scopes.decl_of(value) else { continue };
            if decl.node != init || !as_written(&scopes, init) {
                continue;
            }
            cx.report(
                value,
                format!("`{}` is initialized with itself, before it has a value", text(decl.name)),
            )
            .emit();
        }
    }
}
