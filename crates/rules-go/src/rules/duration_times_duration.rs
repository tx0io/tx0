use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BINARY_EXPR, NAME, STAR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{operator, unparen};

/// `time.Sleep(timeout * time.Second)` with `timeout time.Duration`: a duration already
/// counts nanoseconds, so multiplying it by `time.Second` makes it a billion times longer,
/// and a timeout of five seconds becomes 158 years. A plain number is multiplied by a
/// unit; a duration is used as it is.
///
/// Reported is a product of a unit of `time` (`Nanosecond` to `Hour`) and a variable or
/// parameter declared in the file with the type `time.Duration`.
pub(crate) struct DurationTimesDuration(RuleInfo);

impl DurationTimesDuration {
    pub(crate) fn new() -> Self {
        Self(info(
            "duration-times-duration",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `time.Duration` is multiplied by a unit of time, which scales it a second time",
        ))
    }
}

impl Default for DurationTimesDuration {
    fn default() -> Self {
        Self::new()
    }
}

fn unit(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    matches!(
        scopes.imported(unparen(expr)),
        Some((b"time", b"Nanosecond" | b"Microsecond" | b"Millisecond" | b"Second" | b"Minute" | b"Hour"))
    )
}

fn duration(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Var | DeclKind::Param | DeclKind::Result, ty: Some(ty), .. }) =
        scopes.resolve(expr)
    else {
        return false;
    };
    scopes.imported(ty) == Some((b"time", b"Duration"))
}

impl Rule for DurationTimesDuration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"time") || !cx.text().contains("Duration") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if operator(expr) != Some(STAR) {
                continue;
            }
            let mut operands = expr.children();
            let (Some(a), Some(b)) = (operands.next(), operands.next()) else { continue };
            let found = if unit(&scopes, b) && duration(&scopes, a) {
                a
            } else if unit(&scopes, a) && duration(&scopes, b) {
                b
            } else {
                continue;
            };
            cx.report(
                expr,
                format!("`{}` is already a duration; the unit scales it again", cx.text_of(found)),
            )
            .emit();
        }
    }
}
