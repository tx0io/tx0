use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BASE_EXPR, METHOD_DECL, NAME, OVERRIDE_KW, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, body, has_modifier, name};

use super::info;

/// In the dispose pattern, each class releases its own resources in `Dispose(bool)` and then
/// calls `base.Dispose(disposing)`. An override that forgets the call leaves whatever the
/// base class holds, handles, streams or subscriptions, unreleased. Empty overrides, which
/// say on purpose that nothing is to be done, are left alone.
pub(crate) struct DisposeWithoutBaseCall(RuleInfo);

impl DisposeWithoutBaseCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "dispose-without-base-call",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an override of `Dispose(bool)` does not call the base class's `Dispose(bool)`, so the base resources are not released",
        ))
    }
}

impl Default for DisposeWithoutBaseCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DisposeWithoutBaseCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Dispose"]) {
            return;
        }
        for method in cx.nodes_of(METHOD_DECL) {
            if name(method) != Some(b"Dispose") && name(method) != Some(b"DisposeAsyncCore")
                || !has_modifier(method, OVERRIDE_KW)
            {
                continue;
            }
            let params =
                method.child(PARAM_LIST).map_or(0, |l| l.children().filter(|p| p.kind() == PARAM).count());
            if name(method) == Some(b"Dispose") && params != 1 {
                continue;
            }
            let Some(code) = body(method) else { continue };
            if code.kind() == tx0_csharp::kind::BLOCK && code.children().next().is_none() {
                continue;
            }
            let calls_base = code.descendants().filter_map(Call::of).any(|c| {
                c.receiver.is_some_and(|r| r.kind() == BASE_EXPR) && c.name.text().starts_with(b"Dispose")
            });
            if !calls_base {
                cx.report(
                    method.child(NAME).unwrap_or(method),
                    "this `Dispose` override does not call the base class's `Dispose`",
                )
                .emit();
            }
        }
    }
}
