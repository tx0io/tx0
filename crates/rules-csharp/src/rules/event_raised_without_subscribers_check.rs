use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{EVENT_FIELD_DECL, NAME, NAME_REF, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, enclosing_body, enclosing_type, is_null, members, mentions, operation};

use super::info;

/// A field-like event is `null` until the first handler subscribes, so `Changed(this, e)`
/// throws `NullReferenceException` when there is none. `Changed?.Invoke(this, e)` raises it
/// only when there are handlers. The rule reports direct calls of an event of the same type
/// in a member that never compares the event with `null`.
pub(crate) struct EventRaisedWithoutSubscribersCheck(RuleInfo);

impl EventRaisedWithoutSubscribersCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "event-raised-without-subscribers-check",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an event is raised by calling it directly, which throws when nobody has subscribed",
        ))
    }
}

impl Default for EventRaisedWithoutSubscribersCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EventRaisedWithoutSubscribersCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["event"]) {
            return;
        }
        if cx.nodes_of(EVENT_FIELD_DECL).next().is_none() {
            return;
        }
        for call in cx.nodes_of(tx0_csharp::kind::INVOCATION_EXPR).filter_map(Call::of) {
            if call.receiver.is_some() || call.node.first_child().is_some_and(|c| c.kind() != NAME_REF) {
                continue;
            }
            let name = call.name.text();
            let Some(ty) = enclosing_type(call.node) else { continue };
            let is_event = members(ty).filter(|m| m.kind() == EVENT_FIELD_DECL).any(|e| {
                e.children()
                    .filter(|d| d.kind() == VAR_DECLARATOR)
                    .any(|d| d.child(NAME).is_some_and(|n| n.text() == name))
            });
            if !is_event {
                continue;
            }
            let Some(body) = enclosing_body(call.node) else { continue };
            let checked = body.descendants().any(|n| {
                operation(n).is_some_and(|o| {
                    (o.operator == "==" || o.operator == "!=")
                        && (is_null(o.left) || is_null(o.right))
                        && mentions(n, name)
                }) || (n.kind() == tx0_csharp::kind::IS_EXPR && mentions(n, name))
            });
            if !checked {
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(
                    call.node,
                    format!("the event `{shown}` is raised directly and throws without subscribers"),
                )
                .note("raise it with `?.Invoke`")
                .emit();
            }
        }
    }
}
