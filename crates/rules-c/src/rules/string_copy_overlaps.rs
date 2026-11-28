use tx0_c::kind::{AMP, BINARY_EXPR, INDEX_EXPR, NAME_REF, PLUS, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::{Decl, Scopes};
use crate::syntax::{operation, unparen};

/// `strcpy(s, s + 1)` to drop the first character: the source and the destination
/// overlap, which `strcpy`, `strcat` and `sprintf` do not allow, and with some C
/// libraries the result is garbled. `memmove` copies within one buffer.
///
/// Both arguments must be the same variable, one of them with an offset added or indexed.
pub(crate) struct StringCopyOverlaps(RuleInfo);

impl StringCopyOverlaps {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-copy-overlaps",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a string is copied or appended within the same buffer, so source and destination overlap",
        ))
    }
}

impl Default for StringCopyOverlaps {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringCopyOverlaps {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"strcpy", b"strcat", b"strncpy", b"strncat"]) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let (Some(dst), Some(src)) = (args.first(), args.get(1)) else { continue };
            let (Some((a, a_offset)), Some((b, b_offset))) = (base(&scopes, *dst), base(&scopes, *src))
            else {
                continue;
            };
            if a != b || !(a_offset || b_offset) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                call.node,
                format!("`{name}` copies within one buffer, so source and destination overlap"),
            )
            .note("use `memmove`, which allows overlap")
            .emit();
        }
    }
}

/// The variable an address points into, and whether an offset is added: `p`, `p + n`,
/// `&p[i]`.
fn base<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'_>) -> Option<(Decl<'a>, bool)> {
    let expr = unparen(expr);
    if expr.kind() == NAME_REF {
        return scopes.decl_of(expr).map(|d| (d, false));
    }
    if expr.kind() == BINARY_EXPR {
        let op = operation(expr).filter(|o| o.op() == PLUS)?;
        let decl = scopes.decl_of(op.left)?;
        return Some((decl, true));
    }
    if expr.kind() == PREFIX_EXPR && expr.first_token().is_some_and(|t| t.kind() == AMP) {
        let inner = unparen(expr.first_child()?);
        if inner.kind() == INDEX_EXPR {
            let decl = scopes.decl_of(inner.first_child()?)?;
            let index = inner.children().nth(1)?;
            let zero = crate::facts::constant(index) == Some(0);
            return Some((decl, !zero));
        }
    }
    None
}
