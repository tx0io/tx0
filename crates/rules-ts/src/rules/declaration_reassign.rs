use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{BindingKind, Scopes, writes_to};
use crate::syntax::{token_span, token_str};

/// `function handler() {} ... handler = null;` or `class Cache {} ... Cache = new Map();`:
/// assigning to the name of a function or class declaration replaces it for all code that
/// runs afterwards. Declarations read as fixed, and such an assignment is usually a mix-up
/// with a variable of a similar name.
///
/// Wrapping a function on purpose, as `fn = memoize(fn)`, is written this way too, which is
/// why the rule is recommended rather than on by default; a variable for the wrapped
/// function says the same without the surprise.
pub(crate) struct DeclarationReassign(RuleInfo);

impl DeclarationReassign {
    pub(crate) fn new() -> Self {
        Self(info(
            "declaration-reassign",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the name of a function or class declaration is assigned another value",
        ))
    }
}

impl Default for DeclarationReassign {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeclarationReassign {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (binding, reference) in writes_to(&scopes, &[BindingKind::Function, BindingKind::Class]) {
            let name = token_str(reference.token);
            let symbol = crate::symbol(reference.token.parent());
            cx.report_span(token_span(reference.token), symbol, {
                let what = if binding.kind == BindingKind::Class { "class" } else { "function" };
                format!("`{name}` names a {what} declaration; assigning to it replaces the {what}")
            })
            .label(binding.node, "declared here")
            .emit();
        }
    }
}
