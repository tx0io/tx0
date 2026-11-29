use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, IDENT, NAME, RAISE_STMT};
use tx0_rule::{Context, Rule};

use crate::defs::{Params, name, own_nodes};
use crate::syntax::unparen;

use super::info;

/// Python propagates the exception of a `with` block on its own when `__exit__` returns a false
/// value. Raising the passed exception again inside `__exit__` adds `__exit__` to the
/// traceback and makes it look as if the context manager failed.
pub(crate) struct ExitReraisesException(RuleInfo);

impl ExitReraisesException {
    pub(crate) fn new() -> Self {
        Self(info(
            "exit-reraises-exception",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "`__exit__` raises the exception it was given, where returning a false value lets it propagate unchanged",
        ))
    }
}

impl Default for ExitReraisesException {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExitReraisesException {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("__exit__") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            if name(def) != Some(b"__exit__") {
                continue;
            }
            let Some(params) = Params::of(def) else { continue };
            let Some(value) = params
                .positional
                .get(2)
                .and_then(|p| p.child_token(IDENT))
                .map(tx0_syntax::SyntaxToken::text)
            else {
                continue;
            };
            for stmt in own_nodes(def).filter(|n| n.kind() == RAISE_STMT) {
                if stmt.first_child().map(unparen).is_some_and(|e| e.kind() == NAME && e.text() == value) {
                    cx.report(
                        stmt,
                        "returning a false value lets the exception propagate without this frame",
                    )
                    .emit();
                }
            }
        }
    }
}
