use tx0_c::kind::{ASSIGN_EXPR, PLUS_EQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `len += snprintf(buf + len, size - len, ...)`: when the output is truncated, `snprintf`
/// returns the length it would have written, so `len` passes `size`, `size - len` wraps
/// around to a huge value, and the next call writes past the buffer.
pub(crate) struct SnprintfResultAccumulated(RuleInfo);

impl SnprintfResultAccumulated {
    pub(crate) fn new() -> Self {
        Self(info(
            "snprintf-result-accumulated",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-787"],
            "the result of `snprintf` is added to an offset or pointer without a check, though it is the length the output would have had",
        ))
    }
}

impl Default for SnprintfResultAccumulated {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SnprintfResultAccumulated {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"snprintf", b"vsnprintf"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let mut node = call.node;
            while let Some(p) = node
                .parent()
                .filter(|p| p.kind() == tx0_c::kind::PAREN_EXPR || p.kind() == tx0_c::kind::CAST_EXPR)
            {
                node = p;
            }
            let Some(parent) = node.parent().filter(|p| p.kind() == ASSIGN_EXPR) else { continue };
            let Some(op) = operation(parent).filter(|o| o.op() == PLUS_EQ && unparen(o.right) == node) else {
                continue;
            };
            if crate::syntax::recovered(parent) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            let target = crate::syntax::one_line(cx, op.left);
            cx.report(parent, format!("`{target}` grows by what `{name}` would have written, past the buffer when the output is cut off")).emit();
        }
    }
}
