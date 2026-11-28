use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{FIELD_ACCESS, METHOD_CALL, NAME_REF};
use tx0_rule::replace;

use super::support::{calls_named, is_string_literal};
use crate::syntax::unparen;

/// `name.equals("admin")` throws `NullPointerException` when `name` is null.
/// `"admin".equals(name)` returns `false` instead, since the literal is never null.
///
/// Reported is `equals` or `equalsIgnoreCase` with a string literal argument on a receiver
/// that is not a literal. The fix swaps them; it is a suggestion, since code may rely on
/// the exception.
pub(crate) struct LiteralLastInEquals(RuleInfo);

impl LiteralLastInEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-last-in-equals",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`equals` is called on a variable with a string literal as argument, which throws when the variable is null where the reverse order returns false",
        ))
    }
}

impl Default for LiteralLastInEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LiteralLastInEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["equals", "equalsIgnoreCase"]) {
            if call.arg_count() != 1 {
                continue;
            }
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            let Some(arg) = call.arguments().next() else { continue };
            if !is_string_literal(arg) || is_string_literal(receiver) {
                continue;
            }
            if ![NAME_REF, FIELD_ACCESS, METHOD_CALL].contains(&receiver.kind()) {
                continue;
            }
            found.push((node, receiver, arg, String::from_utf8_lossy(call.name.text()).into_owned()));
        }
        for (node, receiver, arg, name) in found {
            let text = format!("{}.{name}({})", cx.text_of(arg), cx.text_of(receiver));
            cx.report(node, "the literal first would make this comparison safe against null")
                .fix(Applicability::Unsafe, "call equals on the literal", vec![replace(node, text)])
                .emit();
        }
    }
}
