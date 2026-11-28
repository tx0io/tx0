use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{NAME_REF, NEW_EXPR};

use super::info;

/// By a convention that nearly all JavaScript follows, constructors and classes are named
/// with a capital letter and other functions are not. `new widget()` breaks it, so either
/// the function is a constructor with a misleading name or `new` is applied to a function
/// that does not expect it, which then returns an empty object.
///
/// Reported are `new` expressions whose callee is a plain name starting with a lower-case
/// letter.
pub(crate) struct NewOnLowercaseName(RuleInfo);

impl NewOnLowercaseName {
    pub(crate) fn new() -> Self {
        Self(info(
            "new-on-lowercase-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`new` is applied to a name starting with a lower-case letter",
        ))
    }
}

impl Default for NewOnLowercaseName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NewOnLowercaseName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(NEW_EXPR) {
            let Some(callee) = expr.children().next().filter(|c| c.kind() == NAME_REF) else { continue };
            if callee.text().first().is_some_and(u8::is_ascii_lowercase) {
                let message = format!(
                    "`{}` is called with `new` but named like a plain function",
                    String::from_utf8_lossy(callee.text())
                );
                cx.report(callee, message).emit();
            }
        }
    }
}
