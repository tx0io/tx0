use tx0_c::kind::{SIZEOF_EXPR, TYPE_NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};
use crate::types::{Derived, type_of};

/// `memset(p, 0, sizeof(p))`, where `p` is a pointer: the length is the size of the
/// pointer, not of what it points to, so only the first 4 or 8 bytes are written. The size
/// of `*p` or of the buffer was meant.
///
/// The function must be the C library's: the file neither declares it nor defines it as a
/// macro. The pointer must be declared in the file as a pointer, not as an array, and not
/// as a pointer to a pointer, for which the two sizes agree.
pub(crate) struct SizeofPointerLength(RuleInfo);

impl SizeofPointerLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "sizeof-pointer-length",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the length passed with a buffer is the size of the pointer to it",
        ))
    }
}

impl Default for SizeofPointerLength {
    fn default() -> Self {
        Self::new()
    }
}

/// Functions that take a buffer and its length: the positions of the buffers and of the
/// length.
const FUNCTIONS: [(&str, &[usize], usize); 13] = [
    ("memset", &[0], 2),
    ("memcpy", &[0, 1], 2),
    ("memmove", &[0, 1], 2),
    ("memcmp", &[0, 1], 2),
    ("strncpy", &[0], 2),
    ("strncmp", &[0, 1], 2),
    ("strlcpy", &[0], 2),
    ("strlcat", &[0], 2),
    ("snprintf", &[0], 1),
    ("vsnprintf", &[0], 1),
    ("bzero", &[0], 1),
    ("fgets", &[0], 1),
    ("memchr", &[0], 2),
];

impl Rule for SizeofPointerLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(tx0_c::kind::CALL_EXPR).filter_map(Call::of) {
            let Some(&(name, buffers, length)) =
                FUNCTIONS.iter().find(|(name, _, _)| call.name() == name.as_bytes())
            else {
                continue;
            };
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(size) = args.get(length).copied().and_then(sizeof_operand) else { continue };
            let Some(decl) = scopes.decl_of(size) else { continue };
            let same = buffers.iter().any(|&b| args.get(b).and_then(|a| scopes.decl_of(*a)) == Some(decl));
            if !same || !decl.is_object() || !single_pointer(&scopes, size) || !as_written(&scopes, call.node)
            {
                continue;
            }
            let pointer = String::from_utf8_lossy(decl.name.text()).into_owned();
            cx.report(args[length], format!("`sizeof({pointer})` is the size of the pointer, not of what `{pointer}` points to"))
                .label(decl.node, "declared as a pointer")
                .note(format!("`{name}` gets the length of the buffer here; `sizeof(*{pointer})` or the buffer's size was probably meant"))
                .emit();
        }
    }
}

/// The expression `sizeof` is applied to, as in `sizeof p` or `sizeof(p)`.
pub(crate) fn sizeof_operand(expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let expr = unparen(expr);
    if expr.kind() != SIZEOF_EXPR {
        return None;
    }
    expr.first_child().filter(|c| c.kind() != TYPE_NAME).map(unparen)
}

/// Whether an expression is declared as a pointer to something other than a pointer.
fn single_pointer<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>) -> bool {
    type_of(scopes, expr).is_some_and(|t| {
        t.is_pointer() && !matches!(t.derived.get(1), Some(Derived::Pointer { .. } | Derived::Function))
    })
}
