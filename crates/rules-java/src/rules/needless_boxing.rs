use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_TYPE, NEW_EXPR};

use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, unparen};
use crate::types::names_class;

/// `Integer.valueOf(text).intValue()` boxes the parsed number only to unbox it again, and
/// `new Integer(count).toString()` creates an object only to print it. `Integer.parseInt`
/// and `Integer.toString(count)` do the same without the box.
///
/// Reported is `intValue()` and its kin, or `toString()`, called directly on
/// `Integer.valueOf(...)`, `new Integer(...)` and the same for the other numeric boxes and
/// `Boolean`.
pub(crate) struct NeedlessBoxing(RuleInfo);

impl NeedlessBoxing {
    pub(crate) fn new() -> Self {
        Self(info(
            "needless-boxing",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a box is created only to convert or print its value, where a static method does it directly",
        ))
    }
}

impl Default for NeedlessBoxing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NeedlessBoxing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        let unboxers = [
            "intValue",
            "longValue",
            "doubleValue",
            "floatValue",
            "shortValue",
            "byteValue",
            "booleanValue",
            "toString",
        ];
        for (node, call) in calls_named(cx, &unboxers) {
            if call.arg_count() != 0 {
                continue;
            }
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            let boxed = if receiver.kind() == NEW_EXPR {
                receiver
                    .child(CLASS_TYPE)
                    .and_then(crate::decl::simple_name)
                    .is_some_and(|n| BOXES.iter().any(|b| b.as_bytes() == n))
                    && receiver.child(tx0_java::kind::CLASS_BODY).is_none()
            } else {
                Call::of(receiver).is_some_and(|inner| {
                    inner.named("valueOf")
                        && inner.arg_count() == 1
                        && inner.receiver.is_some_and(|r| {
                            BOXES.iter().any(|b| names_class(&scopes, r, &format!("java.lang.{b}")))
                        })
                })
            };
            if boxed {
                found.push((
                    node,
                    format!("`{}` creates a box only to convert its value", one_line(cx, node)),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

const BOXES: [&str; 7] = ["Integer", "Long", "Double", "Float", "Short", "Byte", "Boolean"];
