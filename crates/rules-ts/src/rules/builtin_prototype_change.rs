use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ASSIGN_EXPR, CALL_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, member, recovered, unparen};

/// `Array.prototype.last = function () { ... }`: adding to or changing the prototype of a
/// built-in changes every array, string or object in the program, including those of
/// libraries that do not expect it. Names can clash with methods a later version of the
/// language adds, and `for-in` loops start to see the new property.
///
/// Reported are assignments to a member of `X.prototype` and `Object.defineProperty` or
/// `Object.defineProperties` on `X.prototype`, where `X` is a global built-in such as
/// `Array`, `Object`, `String` or `Promise`. Polyfills do this on purpose, which is why the
/// rule is recommended rather than on by default.
pub(crate) struct BuiltinPrototypeChange(RuleInfo);

impl BuiltinPrototypeChange {
    pub(crate) fn new() -> Self {
        Self(info(
            "builtin-prototype-change",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the prototype of a built-in such as `Array` gains or changes a member for the whole program",
        ))
    }
}

impl Default for BuiltinPrototypeChange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BuiltinPrototypeChange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR, CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(target) = assign.first_child() else { continue };
            let Some((object, _)) = member(target) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name) = builtin_prototype(scopes, object) else { continue };
            if recovered(assign) {
                continue;
            }
            cx.report(target, format!("this changes `{name}.prototype` for all code in the program")).emit();
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, "defineProperty" | "defineProperties")) = call.first_child().and_then(member)
            else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.global(object) != Some("Object") {
                continue;
            }
            let Some(first) = arguments(call).first().copied() else { continue };
            let Some(name) = builtin_prototype(scopes, first) else { continue };
            if recovered(call) {
                continue;
            }
            cx.report(call, format!("this changes `{name}.prototype` for all code in the program")).emit();
        }
    }
}

/// The name of the built-in whose prototype an expression is, as `Array` for
/// `Array.prototype`.
fn builtin_prototype(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<&'static str> {
    let (owner, "prototype") = member(unparen(expr))? else { return None };
    let name = scopes.global(owner)?;
    name.starts_with(|c: char| c.is_ascii_uppercase())
        .then_some(name)
        .filter(|n| !["Infinity", "NaN"].contains(n))
}
