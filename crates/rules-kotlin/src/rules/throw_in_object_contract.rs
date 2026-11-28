use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Collections call `equals` and `hashCode`, and loggers, debuggers and string templates call
/// `toString`, at moments the class does not choose. An exception there surfaces far from
/// its cause, or hides the message that was being logged. These functions are expected to
/// return a value for every object.
pub(crate) struct ThrowInObjectContract(RuleInfo);

impl ThrowInObjectContract {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-in-equals-hashcode-tostring",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`equals`, `hashCode` or `toString` throws, though callers such as collections and loggers expect them to return",
        ))
    }
}

impl Default for ThrowInObjectContract {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowInObjectContract {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !has_modifier(decl, OVERRIDE_KW)
                || !matches!(name_of(decl), Some("equals" | "hashCode" | "toString"))
            {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            for node in std::iter::once(body).chain(descendants_within(body, |n| {
                !matches!(n.kind(), LAMBDA_EXPR | FUN_DECL | CLASS_DECL | OBJECT_LITERAL | TRY_EXPR)
            })) {
                if node.kind() != THROW_EXPR {
                    continue;
                }
                let name = name_of(decl).unwrap_or("this function").to_owned();
                cx.report(node, format!("`{name}` throws, which its callers do not expect"))
                    .note("return a value for every object")
                    .emit();
            }
        }
    }
}
