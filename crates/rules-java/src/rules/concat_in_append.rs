use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{built_string, calls_named};
use crate::scope::Scopes;
use crate::syntax::unparen;
use crate::types::{Type, type_of};

/// `builder.append("x=" + x)` builds a temporary string with `+` and then copies it into
/// the builder. Chained calls, `builder.append("x=").append(x)`, append each part directly.
///
/// Reported when the receiver is known to be a `StringBuilder` and the argument concatenates
/// a string literal with a value that is not a constant.
pub(crate) struct ConcatInAppend(RuleInfo);

impl ConcatInAppend {
    pub(crate) fn new() -> Self {
        Self(info(
            "concat-in-append",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "the argument of `StringBuilder.append` is built with `+`",
        ))
    }
}

impl Default for ConcatInAppend {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConcatInAppend {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["append"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (_, call) in calls_named(cx, &["append"]) {
            let Some(receiver) = call.receiver else { continue };
            if type_of(&scopes, receiver) != Some(Type::Class("java.lang.StringBuilder"))
                || call.arg_count() != 1
            {
                continue;
            }
            let Some(arg) = call.arguments().next().map(unparen) else { continue };
            if arg.kind() == BINARY_EXPR && built_string(arg) {
                found.push(arg);
            }
        }
        for arg in found {
            cx.report(arg, "this string is built with `+` before it is appended")
                .note("appending each part with its own `append` call skips the temporary string")
                .emit();
        }
    }
}
