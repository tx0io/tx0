use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, method_call};

/// `f.Seek(io.SeekStart, 0)`: `Seek` takes the offset first and the origin second, so this
/// call moves to offset 0 from the current position, or wherever the second argument
/// points, rather than to the start. The arguments are swapped.
///
/// Reported is a call of a method `Seek` with two arguments whose first is one of the
/// constants `io.SeekStart`, `io.SeekCurrent`, `io.SeekEnd` or their deprecated forms in
/// `os`, resolved through the imports, and whose second is not.
pub(crate) struct SeekArgumentsSwapped(RuleInfo);

impl SeekArgumentsSwapped {
    pub(crate) fn new() -> Self {
        Self(info(
            "seek-arguments-swapped",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`Seek` is given the origin as its offset and the offset as its origin",
        ))
    }
}

impl Default for SeekArgumentsSwapped {
    fn default() -> Self {
        Self::new()
    }
}

fn whence(scopes: &Scopes<'_>, expr: tx0_syntax::SyntaxNode<'_>) -> bool {
    matches!(
        scopes.imported(crate::syntax::unparen(expr)),
        Some(
            (b"io", b"SeekStart" | b"SeekCurrent" | b"SeekEnd")
                | (b"os", b"SEEK_SET" | b"SEEK_CUR" | b"SEEK_END")
        )
    )
}

impl Rule for SeekArgumentsSwapped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if (!scope::imports(tree, b"io") && !scope::imports(tree, b"os")) || !cx.text().contains("Seek(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, b"Seek")) = method_call(call) else { continue };
            let [offset, origin] = arguments(call)[..] else { continue };
            if whence(&scopes, offset) && !whence(&scopes, origin) {
                cx.report(call, "the offset and the origin of `Seek` are swapped")
                    .note("pass the offset first, then the origin")
                    .emit();
            }
        }
    }
}
