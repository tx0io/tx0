use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `equals(other: Any?)` is called with objects of any type, and its contract asks for
/// `false` when the other object is of another type. An `equals` that casts with
/// `other as Point` without first checking the type throws `ClassCastException` instead, and
/// a `HashMap` or `list.contains` holding objects of several types then fails at runtime.
///
/// Reported when `equals` casts its parameter with `as` and its body neither tests the type
/// with `is`, nor compares classes (`javaClass`, `::class`), nor catches exceptions.
pub(crate) struct EqualsUncheckedCast(RuleInfo);

impl EqualsUncheckedCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-unchecked-cast",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`equals` casts its argument without checking its type, throwing instead of returning `false`",
        ))
    }
}

impl Default for EqualsUncheckedCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsUncheckedCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in member_functions_named(cx, "equals") {
            if !has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            let [param] = params(decl)[..] else { continue };
            let Some(name) = name_of(param) else { continue };
            let Some(body) = function_body(decl) else { continue };
            if checks_type(body, name) {
                continue;
            }
            let cast = std::iter::once(body).chain(body.descendants()).find(|n| {
                n.kind() == AS_EXPR
                    && operator(*n).is_some_and(|op| op.kind() == AS_KW)
                    && n.first_child().is_some_and(|l| {
                        let l = unparen(l);
                        l.kind() == NAME_REF && text(l) == name
                    })
            });
            let Some(cast) = cast else { continue };
            cx.report(cast, format!("`{}` throws when `{name}` is of another type", cx.one_line(cast)))
                .note(format!(
                    "check the type first, as `if ({name} !is T) return false`, or cast with `as?`"
                ))
                .emit();
        }
    }
}

/// The member functions named `name` of the classes of the file.
fn member_functions_named<'a>(cx: &Context<'a>, name: &str) -> Vec<SyntaxNode<'a>> {
    cx.nodes_of(FUN_DECL).filter(|f| name_of(*f) == Some(name) && enclosing_class(*f).is_some()).collect()
}

/// Whether a body tests the type of `name`, compares classes, or catches exceptions.
fn checks_type(body: SyntaxNode<'_>, name: &str) -> bool {
    let written = text(body);
    if ["javaClass", "::class", "getClass", "isInstance", "isAssignableFrom", "as?"]
        .iter()
        .any(|w| written.contains(w))
    {
        return true;
    }
    body.descendants().any(|n| match n.kind() {
        TRY_EXPR => true,
        IS_EXPR => n.first_child().is_some_and(|l| text(unparen(l)) == name),
        WHEN_EXPR => {
            n.child(WHEN_SUBJECT).is_some_and(|s| text(s).contains(name))
                && n.descendants().any(|c| c.kind() == WHEN_CONDITION && c.child_token(IS_KW).is_some())
        }
        _ => false,
    })
}
