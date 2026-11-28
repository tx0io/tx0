use tx0_c::kind::{AMP, PREFIX_EXPR, SIZEOF_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{Calls, array_length, char_array};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::unparen;

/// `char name[16], path[256]; snprintf(name, sizeof path, ...)`: the size belongs to
/// another array, larger than the destination, so the function may write past the end of
/// it. This happens when code is copied from one buffer to another.
///
/// Both must be variables declared in the file as arrays of a character type with a
/// literal length.
pub(crate) struct SizeOfLargerBuffer(RuleInfo);

impl SizeOfLargerBuffer {
    pub(crate) fn new() -> Self {
        Self(info(
            "size-of-larger-buffer",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-131"],
            "a buffer is passed with the size of another, larger array",
        ))
    }
}

impl Default for SizeOfLargerBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeOfLargerBuffer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(
            cx,
            &[
                b"memset",
                b"memcpy",
                b"memmove",
                b"strncpy",
                b"strncat",
                b"snprintf",
                b"vsnprintf",
                b"fgets",
                b"strlcpy",
                b"strlcat",
                b"read",
                b"recv",
                b"getcwd",
                b"readlink",
            ],
        ) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let (dst_index, size_index) = match call.name() {
                b"snprintf" | b"vsnprintf" | b"fgets" | b"strlcpy" | b"strlcat" | b"getcwd" => (0, 1),
                b"read" | b"recv" | b"readlink" => (1, 2),
                _ => (0, 2),
            };
            let (Some(dst), Some(size)) = (args.get(dst_index), args.get(size_index)) else { continue };
            let Some(dst) = array_variable(&scopes, *dst) else { continue };
            let size = unparen(*size);
            if size.kind() != SIZEOF_EXPR {
                continue;
            }
            let Some(other) = size.first_child().and_then(|e| array_variable(&scopes, e)) else { continue };
            let (Some(dst_len), Some(other_len)) = (array_length(&dst), array_length(&other)) else {
                continue;
            };
            if other == dst || other_len <= dst_len || !char_array(&dst) || !char_array(&other) {
                continue;
            }
            let (a, b) = (crate::facts::name_of(dst.name), crate::facts::name_of(other.name));
            cx.report(
                size,
                format!("`{a}` holds {dst_len} bytes but is passed with the size of `{b}`, {other_len}"),
            )
            .emit();
        }
    }
}

/// The array variable an expression names, or whose address it takes.
fn array_variable<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'_>) -> Option<Decl<'a>> {
    let mut expr = unparen(expr);
    if expr.kind() == PREFIX_EXPR && expr.first_token().is_some_and(|t| t.kind() == AMP) {
        expr = unparen(expr.first_child()?);
    }
    scopes.decl_of(expr).filter(|d| d.is_object() && d.kind != DeclKind::Parameter)
}
