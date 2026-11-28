use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{METHOD_DECL, PUBLIC_KW};

use crate::decl;

/// `Object.finalize()` is `protected` because only the garbage collector should call it.
/// Widening it to `public` invites calls from anywhere, which run the cleanup while the
/// object is still in use.
///
/// Reported is a public `finalize()` without parameters.
pub(crate) struct PublicFinalize(RuleInfo);

impl PublicFinalize {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-finalize",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "finalize() is overridden as public, so any code can call it",
        ))
    }
}

impl Default for PublicFinalize {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PublicFinalize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if decl::is_method(method, "finalize", 0) && decl::has_modifier(method, PUBLIC_KW) {
                found.push((
                    method.child(tx0_java::kind::NAME).unwrap_or(method),
                    "`finalize` is public here, so any code can call it",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
