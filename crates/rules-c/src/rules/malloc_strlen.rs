use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, unparen};

/// `malloc(strlen(s))`: the length of a string does not count its terminating zero, so a
/// copy of `s` into the new memory writes one byte past its end. `strlen(s) + 1` is the
/// size of a copy.
///
/// Sometimes the memory is meant for the characters alone, without the zero, which is why
/// the rule is not in the default set.
pub(crate) struct MallocStrlen(RuleInfo);

impl MallocStrlen {
    pub(crate) fn new() -> Self {
        Self(info(
            "malloc-strlen",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "memory for a copy of a string is allocated without room for its terminating zero",
        ))
    }
}

impl Default for MallocStrlen {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MallocStrlen {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).text(&["malloc"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("malloc") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(tx0_c::kind::CALL_EXPR).filter_map(Call::of) {
            if call.name() != b"malloc" || !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [size] = args.as_slice() else { continue };
            let Some(inner) = Call::of(unparen(*size)) else { continue };
            if inner.name() != b"strlen" || !library_function(&scopes, inner.name()) {
                continue;
            }
            if inner.arguments().is_none_or(|a| a.len() != 1) || !as_written(&scopes, call.node) {
                continue;
            }
            let text = one_line(cx, *size);
            cx.report(*size, format!("`{text}` leaves no room for the terminating zero"))
                .note("a copy of a string needs its length plus one byte")
                .emit();
        }
    }
}
