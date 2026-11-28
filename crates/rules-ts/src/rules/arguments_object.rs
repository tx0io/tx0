use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARROW_FUNCTION, MEMBER_EXPR, NAME_REF};

use super::{info, shape};
use crate::scope::{Scopes, Target};
use crate::syntax::member;

/// The `arguments` object is array-like but not an array, it hides how many parameters a
/// function takes, and in sloppy code it is tied to the named parameters. A rest
/// parameter, `...args`, is a real array and appears in the signature.
///
/// Reported are uses of `arguments` that do not refer to a variable of that name, inside a
/// function other than an arrow function, which has no `arguments` of its own.
/// `arguments.callee` and `arguments.caller` are left to `legacy-introspection`.
pub(crate) struct ArgumentsObject(RuleInfo);

impl ArgumentsObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "arguments-object",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function reads the `arguments` object instead of a rest parameter",
        ))
    }
}

impl Default for ArgumentsObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArgumentsObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NAME_REF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for name in cx.nodes_of(NAME_REF) {
            if name.text() != b"arguments" || matches!(scopes.resolve(name), Target::Variable(_)) {
                continue;
            }
            let legacy =
                name.parent().filter(|p| p.kind() == MEMBER_EXPR).and_then(member).is_some_and(
                    |(object, property)| object == name && matches!(property, "callee" | "caller"),
                );
            if legacy {
                continue;
            }
            let function = name.ancestors().find(|a| shape::is_function(*a) && a.kind() != ARROW_FUNCTION);
            if function.is_some() {
                cx.report(name, "`arguments` is read here; a rest parameter makes the arguments an array")
                    .emit();
            }
        }
    }
}
