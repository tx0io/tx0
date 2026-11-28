use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{NEW_EXPR, PAREN_EXPR, THROW_EXPR};
use tx0_rule::{Context, Rule};

use super::info;

/// `throw new std::runtime_error("...")`: the exception thrown is a pointer, which
/// `catch (const std::exception&)` does not catch, and whose object nobody deletes. C++
/// exceptions are thrown by value: `throw std::runtime_error("...")`.
pub(crate) struct ThrowNew(RuleInfo);

impl ThrowNew {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-new",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an exception is thrown as a pointer made with `new`, which handlers for the type do not catch",
        ))
    }
}

impl Default for ThrowNew {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowNew {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let throws: Vec<_> = cx.nodes_of(THROW_EXPR).collect();
        for throw in throws {
            let mut operand = throw.children().next();
            while let Some(node) = operand.filter(|n| n.kind() == PAREN_EXPR) {
                operand = node.children().next();
            }
            let Some(new) = operand.filter(|n| n.kind() == NEW_EXPR) else { continue };
            cx.report(new, "the exception is a pointer made with `new`")
                .note("throw the exception object itself, without `new`")
                .emit();
        }
    }
}
