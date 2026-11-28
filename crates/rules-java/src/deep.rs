//! Records of Java methods for the checks across calls of `tx0-deep`.
//!
//! Records are written next to the flow records of [`crate::taint`], keyed alike
//! (`package.Class#method/arity`), and calls find their targets the same way. What the
//! value analysis needs to know of a method comes from its declaration: which parameters
//! are integers (`int`, `long`, `short`, `byte`, `char` and their boxes) and whether the
//! result is one. Every index in Java reads an array, and the index arguments of
//! `substring`, `charAt`, `subList` and their siblings index their receiver. Lambdas have no
//! record. `indexOf` and `lastIndexOf` are not taken as returning -1: on the JDK,
//! elasticsearch and kafka nearly every unchecked use was on a string whose format
//! guarantees the separator.

use tx0_deep::Draft;
use tx0_deep::values::{self, Named};
use tx0_ir::Body;
use tx0_java::kind::{CLASS_TYPE, DIMS, IDENT, METHOD_DECL, PARAM, PARAM_LIST, PRIMITIVE_TYPE};
use tx0_syntax::SyntaxNode;
use tx0_taint::Lang;

use crate::scope::type_child;

/// Methods of `String`, `StringBuilder` and `List` whose arguments index the receiver.
const INDEX_METHODS: &[(&str, &[usize])] = &[
    ("substring", &[0, 1]),
    ("subSequence", &[0, 1]),
    ("charAt", &[0]),
    ("codePointAt", &[0]),
    ("deleteCharAt", &[0]),
    ("setCharAt", &[0]),
    ("subList", &[0, 1]),
];

const INTEGERS: &[&[u8]] = &[b"int", b"long", b"short", b"byte", b"char"];
const BOXES: &[&[u8]] = &[b"Integer", b"Long", b"Short", b"Byte", b"Character"];

fn is_integer(ty: Option<SyntaxNode<'_>>) -> bool {
    let Some(ty) = ty else { return false };
    if ty.kind() == PRIMITIVE_TYPE {
        return ty.last_token().is_some_and(|t| INTEGERS.contains(&t.text()));
    }
    if ty.kind() == CLASS_TYPE {
        let idents: Vec<_> = ty.child_tokens().filter(|t| t.kind() == IDENT).collect();
        return matches!(idents.as_slice(), [one] if BOXES.contains(&one.text()));
    }
    false
}

/// The draft of the record of a method or constructor, keyed as its flow record.
pub(crate) fn draft(node: SyntaxNode<'_>, body: &Body, key: String, lang: &dyn Lang) -> Draft {
    let params: Vec<SyntaxNode<'_>> = node
        .child(PARAM_LIST)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|c| c.kind() == PARAM)
        .collect();
    // `int[] a` and `int a[]` are arrays, not integers.
    let int_params = params.iter().map(|p| p.child(DIMS).is_none() && is_integer(type_child(*p))).collect();
    let int_return = node.kind() == METHOD_DECL && node.child(DIMS).is_none() && is_integer(type_child(node));
    let named = Named {
        lang,
        int_params,
        int_return,
        sequence_params: Vec::new(),
        all_sequences: true,
        // `indexOf` and `lastIndexOf` would be the sentinels of the library, but measured on
        // the JDK, elasticsearch and kafka, 64 of 70 such findings were strings whose format
        // guarantees the separator.
        sentinels: &[],
        index_methods: INDEX_METHODS,
    };
    let mut draft = Draft::new(key, values::arity(body));
    values::analyze(body, &named, &mut draft);
    draft
}
