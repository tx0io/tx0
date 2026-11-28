use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ARROW_FUNCTION, ASSIGN_EXPR, FUNCTION_EXPR, IDENT};

use super::{calls, info, shape};
use crate::syntax::{operation, unparen};

/// A window receives `message` events from every page that holds a reference to it: its
/// opener, frames inside it, or any page that opened it. A handler that acts on
/// `event.data` without looking at `event.origin` lets any of them drive it.
///
/// Reported are function literals given to `window.addEventListener("message", ...)` or
/// assigned to `window.onmessage` that never mention `origin` or `source`. Message
/// handlers of workers, which only hear from the code that created them, are not on
/// `window` and are left alone.
pub(crate) struct MessageOriginUnchecked(RuleInfo);

impl MessageOriginUnchecked {
    pub(crate) fn new() -> Self {
        Self(info(
            "message-origin-unchecked",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-346"],
            "a window `message` handler never reads where the event came from",
        ))
    }
}

impl Default for MessageOriginUnchecked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MessageOriginUnchecked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR, ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut handlers = Vec::new();
        for call in calls::named(cx, &["addEventListener"]) {
            let on_window = calls::receiver(call).and_then(calls::path).is_some_and(|p| p == [b"window"]);
            let args = calls::args(call);
            if on_window && args.first().and_then(|a| calls::string(*a)).as_deref() == Some("message") {
                handlers.extend(args.get(1).copied());
            }
        }
        for assignment in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assignment).filter(|op| op.operator == "=") else { continue };
            if calls::path(op.left).is_some_and(|p| p == [&b"window"[..], b"onmessage"]) {
                handlers.push(op.right);
            }
        }
        for handler in handlers {
            let handler = unparen(handler);
            if (handler.kind() == ARROW_FUNCTION || handler.kind() == FUNCTION_EXPR)
                && !checks_sender(handler)
            {
                let Some(head) = shape::head(handler) else { continue };
                cx.report_span(
                    shape::span_of(head),
                    crate::symbol(handler),
                    "this `message` handler never checks `event.origin`",
                )
                .emit();
            }
        }
    }
}

/// Whether a handler mentions `origin` or `source` anywhere.
fn checks_sender(handler: SyntaxNode<'_>) -> bool {
    handler.tokens().any(|t| {
        t.kind() == IDENT && {
            let text = t.text().to_ascii_lowercase();
            text.windows(6).any(|w| w == b"origin" || w == b"source")
        }
    })
}
