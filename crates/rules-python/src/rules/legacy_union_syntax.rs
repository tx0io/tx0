use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{STRING_LIT, SUBSCRIPT_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};

use crate::api::qualified;
use crate::scope::Scopes;

use super::info;

/// Since Python 3.10, and in annotations of any version with `from __future__ import
/// annotations`, unions are written with `|`: `int | None` reads like what it means and
/// needs no import. Reported are `Optional` and `Union` from `typing` or `typing_extensions`
/// in annotations of parameters, return values and variables. Stubs keep their style.
///
/// Reported only where the project requires Python 3.10 or later, or the module postpones
/// its annotations. A type written as a string, as in `Optional["Node"]`, is left alone in
/// a module that does not postpone them, since `"Node" | None` raises `TypeError` there.
pub(crate) struct LegacyUnionSyntax(RuleInfo);

impl LegacyUnionSyntax {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-union-syntax",
            Tier::All,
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

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PYTHON_PROJECT)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SUBSCRIPT_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        let postponed = crate::version::postponed_annotations(cx);
        if !postponed && !crate::version::at_least(cx, 10) {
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
            if !postponed && has_string_member(subscript) {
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

/// Whether a member of the union in `Optional[...]` or `Union[...]` is a string.
fn has_string_member(subscript: tx0_syntax::SyntaxNode<'_>) -> bool {
    let Some(inner) = subscript.children().nth(1) else { return false };
    if inner.kind() == TUPLE_EXPR {
        inner.children().any(|member| member.kind() == STRING_LIT)
    } else {
        inner.kind() == STRING_LIT
    }
}
