use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{AMP, STAR, UNARY_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::unparen;

/// `*&x` is `x`, and `&*p` is `p` apart from the nil check: the two operators cancel out,
/// so the expression only makes the reader work out that nothing happens. Often a
/// different variable was meant.
///
/// Reported is a dereference of an address, `*&x`, and the address of a dereference,
/// `&*p`, with or without parentheses between them.
pub(crate) struct AddressDereferenced(RuleInfo);

impl AddressDereferenced {
    pub(crate) fn new() -> Self {
        Self(info(
            "address-dereferenced",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an address is dereferenced right where it is taken, or the reverse, which cancels out",
        ))
    }
}

impl Default for AddressDereferenced {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AddressDereferenced {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("*&") && !cx.text().contains("&*") && !cx.text().contains("*(&") {
            return;
        }
        for outer in cx.nodes_of(UNARY_EXPR) {
            let Some(inner) = outer.first_child().map(unparen) else { continue };
            if inner.kind() != UNARY_EXPR {
                continue;
            }
            let star_amp = outer.child_token(STAR).is_some() && inner.child_token(AMP).is_some();
            let amp_star = outer.child_token(AMP).is_some() && inner.child_token(STAR).is_some();
            if star_amp || amp_star {
                cx.report(outer, format!("`{}` cancels out", cx.text_of(outer))).emit();
            }
        }
    }
}
