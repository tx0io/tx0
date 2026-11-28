use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{ARG_LIST, CALL_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::unparen;

/// `errors.New(fmt.Sprintf(format, args...))`, which `fmt.Errorf(format, args...)` says
/// in one call.
///
/// `fmt.Errorf` returns `errors.New` of the formatted text unless the format has a `%w`
/// verb, so the fix is safe when the format is a constant without one. With another
/// format the fix is offered as unsafe, since `%w` would then wrap an error instead of
/// printing `%!w`.
pub(crate) struct ErrorsNewSprintf(RuleInfo);

impl ErrorsNewSprintf {
    pub(crate) fn new() -> Self {
        Self(info(
            "errors-new-sprintf",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`errors.New(fmt.Sprintf(...))` can be written as `fmt.Errorf(...)`",
        ))
    }
}

impl Default for ErrorsNewSprintf {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorsNewSprintf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["errors"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"errors") || !scope::imports(tree, b"fmt") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if call.first_child().and_then(|c| scopes.imported(c)) != Some((b"errors", b"New")) {
                continue;
            }
            let Some([inner]) = arguments(call).map(|a| a.map(unparen)) else { continue };
            let Some(callee) = inner.first_child().filter(|_| inner.kind() == CALL_EXPR) else { continue };
            if scopes.imported(callee) != Some((b"fmt", b"Sprintf")) {
                continue;
            }
            let (Some(package), Some(args)) = (callee.first_child(), inner.child(ARG_LIST)) else { continue };
            let format = args.first_child().and_then(|f| scopes.constant_string(f));
            let applicability =
                if format.is_some_and(|f| !wraps(&f)) { Applicability::Safe } else { Applicability::Unsafe };
            let replacement = format!("{}.Errorf{}", cx.text_of(package), cx.text_of(args));
            let errorf = format!("{}.Errorf", cx.text_of(package));
            cx.report(call, format!("this can be written as `{errorf}(...)`"))
                .fix(applicability, format!("call `{errorf}`"), vec![replace(call, replacement)])
                .emit();
        }
    }
}

/// The arguments of a call that has exactly one.
fn arguments(call: SyntaxNode<'_>) -> Option<[SyntaxNode<'_>; 1]> {
    let mut args = call.child(ARG_LIST)?.children();
    let only = args.next()?;
    args.next().is_none().then_some([only])
}

/// Whether a format has a `%w` verb, which `fmt.Errorf` treats differently from
/// `fmt.Sprintf`.
fn wraps(format: &[u8]) -> bool {
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        while format.get(i).is_some_and(|b| b"#0+- .*[]".contains(b) || b.is_ascii_digit()) {
            i += 1;
        }
        if format.get(i) == Some(&b'w') {
            return true;
        }
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::wraps;

    #[test]
    fn wrapping_verbs() {
        assert!(wraps(b"read: %w"));
        assert!(wraps(b"%[1]w and %-w"));
        assert!(!wraps(b"100%% w"));
        assert!(!wraps(b"%v was %d words"));
    }
}
