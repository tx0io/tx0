use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, METHOD, RETURN_STMT, THROW_STMT};

use super::{info, react};

/// React shows what `render` returns. A `render` without a `return` statement gives
/// `undefined`, which renders nothing in React 18 and throws in older versions; the JSX
/// it builds is lost.
///
/// Reported are `render` methods with a body of classes that extend `Component` or
/// `PureComponent`, if the body has no `return` of its own.
pub(crate) struct RenderWithoutReturn(RuleInfo);

impl RenderWithoutReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "render-without-return",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the `render` method of a class component never returns, so it renders nothing",
        ))
    }
}

impl Default for RenderWithoutReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RenderWithoutReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (_, body) in react::class_components(cx) {
            for method in body.children().filter(|m| m.kind() == METHOD) {
                let Some(name) = crate::syntax::member_name_token(method).filter(|t| t.text() == b"render")
                else {
                    continue;
                };
                let Some(block) = method.child(BLOCK) else { continue };
                let leaves = crate::syntax::own_descendants(block)
                    .iter()
                    .any(|n| n.kind() == RETURN_STMT || n.kind() == THROW_STMT);
                if !leaves {
                    cx.report_span(
                        crate::syntax::token_span(name),
                        crate::symbol(method),
                        "this `render` never returns what it should show",
                    )
                    .emit();
                }
            }
        }
    }
}
