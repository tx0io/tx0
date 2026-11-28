use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, PROPERTY_DECL};

use super::{angular, info};

/// A listener `(click)` on a component's element hears both the component's output and
/// the native click that bubbles from its content, so the handler runs twice or with the
/// wrong kind of value.
///
/// Reported are outputs, declared with `@Output()` or `output()`, named after common DOM
/// events.
pub(crate) struct OutputShadowsDomEvent(RuleInfo);

impl OutputShadowsDomEvent {
    pub(crate) fn new() -> Self {
        Self(info(
            "output-shadows-dom-event",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an Angular output has the name of a native DOM event such as `click` or `change`",
        ))
    }
}

impl Default for OutputShadowsDomEvent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OutputShadowsDomEvent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const EVENTS: &[&str] = &[
            "click",
            "dblclick",
            "change",
            "input",
            "submit",
            "focus",
            "blur",
            "keydown",
            "keyup",
            "keypress",
            "mousedown",
            "mouseup",
            "mouseover",
            "mouseout",
            "mouseenter",
            "mouseleave",
            "select",
            "scroll",
            "resize",
            "load",
            "error",
            "reset",
            "drag",
            "drop",
            "copy",
            "paste",
            "cut",
            "contextmenu",
            "wheel",
            "toggle",
        ];
        for class in angular::classes(cx) {
            let Some(body) = class.body() else { continue };
            let decorated: Vec<_> =
                angular::decorated_members(body, "Output").into_iter().map(|(m, _)| m).collect();
            let signals: Vec<_> = body
                .children()
                .filter(|m| m.kind() == PROPERTY_DECL)
                .filter(|m| {
                    m.children().last().map(crate::syntax::unparen).is_some_and(|c| {
                        c.kind() == CALL_EXPR
                            && crate::syntax::callee(c).is_some_and(|t| t.text() == b"output")
                    })
                })
                .collect();
            for member in decorated.into_iter().chain(signals) {
                let Some(name) = crate::syntax::member_name_token(member) else { continue };
                let text = crate::syntax::token_str(name);
                if EVENTS.contains(&text) {
                    cx.report_span(
                        crate::syntax::token_span(name),
                        crate::symbol(member),
                        format!("the output `{text}` has the name of a native DOM event"),
                    )
                    .emit();
                }
            }
        }
    }
}
