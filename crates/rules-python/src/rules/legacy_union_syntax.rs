use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::SUBSCRIPT_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use crate::api::qualified;
use crate::scope::Scopes;

use super::info;

/// Since Python 3.10, and in annotations of any version with `from __future__ import
/// annotations`, unions are written with `|`: `int | None` reads like what it means and
/// needs no import. Reported are `Optional` and `Union` from `typing` or `typing_extensions`
/// in annotations of parameters, return values and variables. Stubs keep their style.
pub(crate) struct LegacyUnionSyntax(RuleInfo);

impl LegacyUnionSyntax {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-union-syntax",
            Tier::Strict,
            Level::Note,
            &["style"],
            "an annotation uses `Optional[X]` or `Union[X, Y]` where `X | None` and `X | Y` say the same",
        ))
    }
}

impl Default for LegacyUnionSyntax {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyUnionSyntax {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SUBSCRIPT_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        let mut scopes = None;
        for subscript in cx.nodes_of(SUBSCRIPT_EXPR) {
            let Some(value) = subscript.first_child() else { continue };
            if !(value.text().ends_with(b"Optional") || value.text().ends_with(b"Union"))
                || !crate::naming::in_annotation(subscript)
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let message = match qualified(scopes, value).as_deref() {
                Some("typing.Optional" | "typing_extensions.Optional") => {
                    "`Optional[X]` is written `X | None`"
                }
                Some("typing.Union" | "typing_extensions.Union") => "`Union[X, Y]` is written `X | Y`",
                _ => continue,
            };
            cx.report(subscript, message).emit();
        }
    }
}
