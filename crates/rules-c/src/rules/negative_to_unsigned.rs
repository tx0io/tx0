use tx0_c::kind::{ASSIGN_EXPR, EQ, INIT_DECLARATOR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::types::{int_width, type_of};

/// `unsigned mask = -1;`: the value converts to the largest value of the type, which is
/// what is usually meant but reads as a negative number; `UINT_MAX` or `~0u` says it.
pub(crate) struct NegativeToUnsigned(RuleInfo);

impl NegativeToUnsigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "negative-to-unsigned",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a negative constant is assigned to or initializes an unsigned variable",
        ))
    }
}

impl Default for NegativeToUnsigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegativeToUnsigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = crate::syntax::operation(expr).filter(|o| o.op() == EQ) else { continue };
            if crate::facts::constant(op.right).is_some_and(|v| v < 0)
                && type_of(&scopes, op.left)
                    .is_some_and(|t| t.is_unsigned() && t.base != crate::types::Base::Bool)
                && as_written(&scopes, expr)
            {
                found.push(op.right);
            }
        }
        for init in cx.nodes_of(INIT_DECLARATOR) {
            if init.child_token(EQ).is_none() {
                continue;
            }
            let Some(value) = init.children().last() else { continue };
            let Some(name) = init.first_child().and_then(crate::syntax::declarator_name) else { continue };
            let Some(decl) = scopes.declared(name) else { continue };
            if crate::facts::constant(value).is_some_and(|v| v < 0)
                && int_width(&decl).is_some_and(|w| w.unsigned)
            {
                found.push(value);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for value in found {
            let shown = crate::syntax::one_line(cx, value);
            cx.report(value, format!("`{shown}` is stored in an unsigned variable as its largest values"))
                .emit();
        }
    }
}
