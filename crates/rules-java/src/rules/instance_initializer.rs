use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_BODY, CLASS_DECL, INITIALIZER, STATIC_KW};

/// An instance initializer block runs before every constructor body, from a place far
/// from the constructors, so readers of a constructor miss part of what it does.
/// Initializing fields at their declaration or in a constructor keeps it in view.
///
/// Reported is an initializer block without `static` in a named class.
pub(crate) struct InstanceInitializer(RuleInfo);

impl InstanceInitializer {
    pub(crate) fn new() -> Self {
        Self(info(
            "instance-initializer",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a named class has an instance initializer block",
        ))
    }
}

impl Default for InstanceInitializer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InstanceInitializer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INITIALIZER])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for init in cx.nodes_of(INITIALIZER) {
            let named = init
                .parent()
                .filter(|b| b.kind() == CLASS_BODY)
                .and_then(tx0_syntax::SyntaxNode::parent)
                .is_some_and(|c| c.kind() == CLASS_DECL);
            if named
                && !crate::decl::has_modifier(init, STATIC_KW)
                && let Some(brace) = init.first_token()
            {
                found.push(brace);
            }
        }
        for brace in found {
            super::facts::report_token(
                cx,
                brace,
                "an instance initializer runs before every constructor, away from them",
            );
        }
    }
}
