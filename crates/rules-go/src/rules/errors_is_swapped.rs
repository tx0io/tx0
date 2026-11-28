use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, IDENT, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, unparen};

/// `errors.Is(ErrNotFound, err)`: `errors.Is` walks the chain of its first argument and
/// compares each error with the second, so with the sentinel first it unwraps the
/// sentinel and finds a wrapped `err` never. The error under test comes first.
///
/// Reported is a call of `errors.Is` whose first argument is a sentinel, a name or a
/// member of a package whose name starts with `Err` or is `EOF`, `Canceled` or
/// `DeadlineExceeded`, and whose second argument is not.
pub(crate) struct ErrorsIsSwapped(RuleInfo);

impl ErrorsIsSwapped {
    pub(crate) fn new() -> Self {
        Self(info(
            "errors-is-swapped",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the arguments of `errors.Is` are swapped, with the sentinel first",
        ))
    }
}

impl Default for ErrorsIsSwapped {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether an expression names a sentinel error by the conventions of the standard
/// library: `ErrX`, `pkg.ErrX`, `io.EOF`, `context.Canceled`.
pub(crate) fn sentinel(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let name = match expr.kind() {
        k if k == NAME => expr.text(),
        k if k == SELECTOR_EXPR => match expr.child_token(IDENT) {
            Some(member) => member.text(),
            None => return false,
        },
        _ => return false,
    };
    let err = name.len() > 3 && name.starts_with(b"Err") && name[3].is_ascii_uppercase();
    err || matches!(name, b"EOF" | b"ErrUnexpectedEOF" | b"Canceled" | b"DeadlineExceeded")
}

impl Rule for ErrorsIsSwapped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"errors") || !cx.text().contains("Is(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"errors", b"Is")) {
                continue;
            }
            let [first, second] = arguments(call)[..] else { continue };
            if sentinel(first) && !sentinel(second) {
                cx.report(
                    call,
                    "the sentinel is the first argument of `errors.Is`, so a wrapped error is never found",
                )
                .note("pass the error first and the sentinel second")
                .emit();
            }
        }
    }
}
