//! Records of Go functions for the checks across calls of `tx0-deep`.
//!
//! Records are written next to the flow records of [`crate::taint`], keyed alike, and calls
//! find their targets the same way. What the value analysis needs to know of a function
//! comes from its declaration: which parameters are integers (`int`, `uint32`, `byte` and
//! the other predeclared integer types), which are slices, arrays or strings, which an
//! index reads within bounds or panics, and whether the function has a single integer
//! result. Function literals have no record. The `Index` functions of `strings`, `bytes`
//! and `slices` return -1 when they find nothing, which slicing or indexing with their
//! result unchecked turns into a panic.

use tx0_deep::Draft;
use tx0_deep::values::{self, Named};
use tx0_go::kind::{ARRAY_TYPE, ELLIPSIS, IDENT, PARAM_DECL, PARAM_LIST, RESULT, SLICE_TYPE, TYPE_NAME};
use tx0_ir::Body;
use tx0_syntax::SyntaxNode;
use tx0_taint::Lang;

/// The predeclared integer types.
const INTEGERS: &[&[u8]] = &[
    b"int", b"int8", b"int16", b"int32", b"int64", b"uint", b"uint8", b"uint16", b"uint32", b"uint64",
    b"uintptr", b"byte", b"rune",
];

/// Functions of the standard library that return -1 when they find nothing.
const SENTINELS: &[&str] = &[
    "strings.Index",
    "strings.IndexByte",
    "strings.IndexRune",
    "strings.IndexAny",
    "strings.IndexFunc",
    "strings.LastIndex",
    "strings.LastIndexByte",
    "strings.LastIndexAny",
    "strings.LastIndexFunc",
    "bytes.Index",
    "bytes.IndexByte",
    "bytes.IndexRune",
    "bytes.IndexAny",
    "bytes.IndexFunc",
    "bytes.LastIndex",
    "bytes.LastIndexByte",
    "bytes.LastIndexAny",
    "bytes.LastIndexFunc",
    "slices.Index",
    "slices.IndexFunc",
];

fn is_integer(ty: SyntaxNode<'_>) -> bool {
    if ty.kind() != TYPE_NAME {
        return false;
    }
    let idents: Vec<_> = ty.child_tokens().filter(|t| t.kind() == IDENT).collect();
    matches!(idents.as_slice(), [one] if INTEGERS.contains(&one.text()))
}

fn is_sequence(ty: SyntaxNode<'_>) -> bool {
    match ty.kind() {
        k if k == SLICE_TYPE || k == ARRAY_TYPE => true,
        k if k == TYPE_NAME => ty.text() == b"string",
        _ => false,
    }
}

/// The types of the parameters of a declaration's list, one per name, up to a variadic
/// one.
fn param_types(list: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let mut out = Vec::new();
    for decl in list.children().filter(|n| n.kind() == PARAM_DECL) {
        if decl.child_token(ELLIPSIS).is_some() {
            break;
        }
        let Some(ty) = decl.children().last() else { break };
        let names = decl.child_tokens().filter(|t| t.kind() == IDENT).count().max(1);
        out.extend(std::iter::repeat_n(ty, names));
    }
    out
}

/// Whether a function has exactly one result, of an integer type.
fn int_result(func: SyntaxNode<'_>) -> bool {
    let Some(result) = func.child(RESULT) else { return false };
    let decls: Vec<_> = result.children().filter(|n| n.kind() == PARAM_DECL).collect();
    match decls.as_slice() {
        [] => result.first_child().is_some_and(is_integer),
        [one] => {
            one.child_tokens().filter(|t| t.kind() == IDENT).count() <= 1
                && one.children().last().is_some_and(is_integer)
        }
        _ => false,
    }
}

/// The draft of the record of a function declaration, keyed as its flow record.
pub(crate) fn draft(func: SyntaxNode<'_>, body: &Body, key: String, lang: &dyn Lang) -> Draft {
    let params = func.child(PARAM_LIST).map(param_types).unwrap_or_default();
    let named = Named {
        lang,
        int_params: params.iter().map(|t| is_integer(*t)).collect(),
        int_return: int_result(func),
        sequence_params: params.iter().map(|t| is_sequence(*t)).collect(),
        all_sequences: false,
        sentinels: SENTINELS,
        index_methods: &[],
    };
    let mut draft = Draft::new(key, values::arity(body));
    values::analyze(body, &named, &mut draft);
    draft
}
