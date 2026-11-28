use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, NAME};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes, Target};
use crate::syntax::{If, arguments, called, inside, is_nil, operator, unparen};

/// ```go
/// if err == nil {
///     return fmt.Errorf("parse %s: %w", name, err)
/// }
/// ```
/// In the branch where `err` was just found to be nil, wrapping it gives an error whose
/// text ends in `%!w(<nil>)` and whose chain holds nothing. The condition is usually
/// inverted, or another error was meant.
///
/// Reported is a call of `fmt.Errorf` with a `%w` verb that passes a variable inside the
/// `then` branch of an `if` whose condition is `v == nil` for the same variable, when
/// the branch does not assign the variable first.
pub(crate) struct NilErrorWrapped(RuleInfo);

impl NilErrorWrapped {
    pub(crate) fn new() -> Self {
        Self(info(
            "nil-error-wrapped",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an error is wrapped in the branch where it was found to be nil",
        ))
    }
}

impl Default for NilErrorWrapped {
    fn default() -> Self {
        Self::new()
    }
}

/// The variable that a condition compares with nil by `==`.
fn tested_nil<'a>(scopes: &Scopes<'_>, cond: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let cond = unparen(cond);
    if operator(cond) != Some(tx0_go::kind::EQ_EQ) {
        return None;
    }
    let mut operands = cond.children();
    let (a, b) = (operands.next()?, operands.next()?);
    let var = if is_nil(scopes, b) {
        a
    } else if is_nil(scopes, a) {
        b
    } else {
        return None;
    };
    (unparen(var).kind() == NAME).then(|| unparen(var))
}

impl Rule for NilErrorWrapped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"fmt") || !cx.text().contains("%w") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"fmt", b"Errorf")) {
                continue;
            }
            let args = arguments(call);
            let Some(format) = args.first().and_then(|f| scopes.constant_string(*f)) else { continue };
            if !format.windows(2).any(|w| w == b"%w") {
                continue;
            }
            for arg in args.iter().skip(1).map(|a| unparen(*a)).filter(|a| a.kind() == NAME) {
                let Target::Decl(decl) = scopes.resolve(arg) else { continue };
                let guarded = call.ancestors().filter(|a| a.kind() == tx0_go::kind::IF_STMT).any(|stmt| {
                    let Some(parts) = If::of(stmt) else { return false };
                    let Some(var) = tested_nil(&scopes, parts.condition) else { return false };
                    inside(call, parts.then)
                        && matches!(scopes.resolve(var), Target::Decl(d) if d.name == decl.name)
                        && !crate::syntax::may_change(parts.then, arg.text())
                });
                if guarded {
                    cx.report(arg, format!("`{}` is nil here, so nothing is wrapped", cx.text_of(arg)))
                        .emit();
                }
            }
        }
    }
}
