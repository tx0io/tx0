use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::scope::Scopes;
use crate::syntax::{Call, may_vary, one_line, same_tokens, unparen};

/// `strncpy(dst, src, strlen(src))`: the limit is taken from the source instead of the
/// destination, so it protects nothing, and since it stops just before the terminating
/// zero, `dst` is left without one. The size of `dst` was meant, or `memcpy` if copying
/// the characters alone is the point, which is why the rule is not in the default set.
pub(crate) struct StrncpySourceLength(RuleInfo);

impl StrncpySourceLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "strncpy-source-length",
            Tier::Recommended,
            Level::Warning,
            &["bug", "security", "cwe-805"],
            "the limit of `strncpy` is the length of its source",
        ))
    }
}

impl Default for StrncpySourceLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StrncpySourceLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).text(&["strncpy"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("strncpy") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(tx0_c::kind::CALL_EXPR).filter_map(Call::of) {
            if call.name() != b"strncpy" || !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [_, source, length] = args.as_slice() else { continue };
            let Some(inner) = Call::of(unparen(*length)) else { continue };
            if inner.name() != b"strlen" || !library_function(&scopes, inner.name()) {
                continue;
            }
            let Some(measured) = inner.arguments() else { continue };
            let [measured] = measured.as_slice() else { continue };
            if !same_tokens(unparen(*measured), unparen(*source))
                || may_vary(*source)
                || !as_written(&scopes, call.node)
            {
                continue;
            }
            let text = one_line(cx, *source);
            cx.report(
                *length,
                format!("the limit is the length of the source `{text}`, not the room in the destination"),
            )
            .note("the copy stops before the terminating zero and leaves the destination without one")
            .emit();
        }
    }
}
