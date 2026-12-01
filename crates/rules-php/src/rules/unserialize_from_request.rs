use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ARRAY_ELEMENT, ARRAY_EXPR, FALSE_KW};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{info, report_input};
use crate::syntax::{calls, literal_keyword, string_value};

/// `unserialize($_COOKIE['cart'])`: unserializing what the request sent lets the sender
/// create objects of any loaded class, whose magic methods then run with values of their
/// choice. Use `json_decode` for data from outside. A call that limits the classes with
/// `['allowed_classes' => false]` or a list of classes is left alone.
pub(crate) struct UnserializeFromRequest(RuleInfo);

impl UnserializeFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "unserialize-from-request",
            Tier::Default,
            Level::Error,
            &["security", "cwe-502"],
            "request input is unserialized",
        ))
    }
}

/// Whether the options of `unserialize` limit the classes it may create:
/// `['allowed_classes' => false]` or a list of classes.
fn limits_classes(options: SyntaxNode<'_>) -> bool {
    options.kind() == ARRAY_EXPR
        && options.children().filter(|e| e.kind() == ARRAY_ELEMENT).any(|element| {
            let mut parts = element.children();
            let (Some(key), Some(value)) = (parts.next(), parts.next()) else { return false };
            string_value(key).is_some_and(|k| k == "allowed_classes")
                && (literal_keyword(value) == Some(FALSE_KW) || value.kind() == ARRAY_EXPR)
        })
}

impl Rule for UnserializeFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let sinks: Vec<_> = calls(cx)
            .filter(|c| matches!(c.name(), "unserialize" | "maybe_unserialize"))
            .filter(|c| !c.arg(1).is_some_and(limits_classes))
            .filter_map(|c| Some((c.node, c.arg(0)?)))
            .collect();
        for (call, arg) in sinks {
            report_input(
                cx,
                call,
                arg,
                "the unserialized data",
                "decode data from outside with `json_decode`",
            );
        }
    }
}
