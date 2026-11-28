use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CATCH_CLAUSE, LITERAL, METHOD_DECL, NULL_KW, RETURN_STMT, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{body, has_modifier, is_method};
use crate::syntax::{is_body, unparen};

/// `toString()` and `clone()` that return `null` break what callers rely on: string
/// concatenation prints `null`, `String.valueOf` and loggers may fail, and a clone is
/// expected to be a copy. `toString()` returns some description, and `clone()` a copy or
/// an exception.
///
/// A `return null` in a `catch` block, as after a `CloneNotSupportedException` that cannot
/// happen, is left alone.
pub(crate) struct NullFromToString(RuleInfo);

impl NullFromToString {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-from-to-string",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a method callers rely on for a description or a copy hands back `null`",
        ))
    }
}

impl Default for NullFromToString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullFromToString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD_DECL) {
            let method_name = if is_method(method, "toString", 0) {
                "toString"
            } else if is_method(method, "clone", 0) {
                "clone"
            } else {
                continue;
            };
            if has_modifier(method, STATIC_KW) {
                continue;
            }
            let Some(block) = body(method) else { continue };
            for ret in block.descendants().filter(|n| n.kind() == RETURN_STMT) {
                if ret.ancestors().take_while(|a| *a != block).any(|a| is_body(a) || a.kind() == CATCH_CLAUSE)
                {
                    continue;
                }
                let Some(value) = ret.first_child().map(unparen) else { continue };
                if value.kind() == LITERAL && value.first_token().is_some_and(|t| t.kind() == NULL_KW) {
                    cx.report(ret, format!("`{method_name}()` returns `null`"))
                        .note(if method_name == "toString" {
                            "callers expect a description; return an empty or placeholder string"
                        } else {
                            "callers expect a copy; throw `CloneNotSupportedException` instead"
                        })
                        .emit();
                }
            }
        }
    }
}
