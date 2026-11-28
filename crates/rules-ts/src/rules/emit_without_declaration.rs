use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{info, vue};
use crate::syntax::{arguments, callee, string_constant};

/// The `emits` option documents the events a component sends and lets Vue tell them from
/// native events, which otherwise fall through to the root element as listeners. A
/// component that emits without declaring them hides its interface.
///
/// Reported are `this.$emit` calls with a literal event name in components without an
/// `emits` option, and calls of the `emit` of `setup`'s context in such components.
pub(crate) struct EmitWithoutDeclaration(RuleInfo);

impl EmitWithoutDeclaration {
    pub(crate) fn new() -> Self {
        Self(info(
            "emit-without-declaration",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a Vue component emits events without declaring them in `emits`",
        ))
    }
}

impl Default for EmitWithoutDeclaration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmitWithoutDeclaration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            if vue::member(options, "emits").is_some() {
                continue;
            }
            for call in options.descendants().filter(|n| n.kind() == CALL_EXPR) {
                let Some(target) = callee(call) else { continue };
                if !matches!(target.text(), b"this.$emit" | b"ctx.emit" | b"context.emit") {
                    continue;
                }
                if let Some(event) = arguments(call).first().and_then(|a| string_constant(*a)) {
                    cx.report(call, format!("the event `{event}` is not declared in `emits`")).emit();
                }
            }
        }
    }
}
