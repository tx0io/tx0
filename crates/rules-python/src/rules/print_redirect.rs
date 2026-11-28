use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BINARY_EXPR, EXPR_STMT, SHR, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `print >> sys.stderr, "failed"`: Python 2's way to print to a file. In Python 3,
/// `print` is a function, and this shifts the function right by the file, which raises
/// `TypeError`. `print("failed", file=sys.stderr)` is the Python 3 form.
pub(crate) struct PrintRedirect(RuleInfo);

impl PrintRedirect {
    pub(crate) fn new() -> Self {
        Self(info(
            "print-redirect",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`print >> file` is written as in Python 2",
        ))
    }
}

impl Default for PrintRedirect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrintRedirect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(mut expr) = stmt.first_child().map(unparen) else { continue };
            if expr.kind() == TUPLE_EXPR {
                let Some(first) = expr.first_child() else { continue };
                expr = unparen(first);
            }
            if expr.kind() != BINARY_EXPR || expr.child_token(SHR).is_none() {
                continue;
            }
            let Some(left) = expr.first_child().filter(|l| l.text() == b"print") else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.builtin(left) != Some("print") {
                continue;
            }
            cx.report(expr, "`print >> file` is Python 2; in Python 3 it raises `TypeError`")
                .note("write `print(..., file=file)`")
                .emit();
        }
    }
}
