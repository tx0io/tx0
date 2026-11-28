use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ARRAY_TYPE, CALL_EXPR, COMPOSITE_LIT, INDEX_EXPR, LITERAL, NAME, SLICE_TYPE, STRING, TYPE_NAME,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, is_builtin_call, unparen};

/// `s[len(s)]`: the indices of a slice, array or string run from 0 to `len(s)-1`, so
/// indexing at the length is always out of range and panics. The last element is
/// `s[len(s)-1]`.
///
/// The indexed expression must be a variable of this file whose declaration shows that it
/// is a slice, an array or a string: by its written type, or by a value that is a slice
/// or array literal, a string literal or a `make` of a slice. Maps, where `m[len(m)]` is a
/// fine key, and values of unknown type are left alone.
pub(crate) struct IndexAtLength(RuleInfo);

impl IndexAtLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-at-length",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a slice, array or string is indexed at its length, which is always out of range",
        ))
    }
}

impl Default for IndexAtLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexAtLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INDEX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(INDEX_EXPR) {
            let parts: Vec<_> = expr.children().collect();
            let [indexed, index] = parts.as_slice() else { continue };
            let (indexed, index) = (unparen(*indexed), unparen(*index));
            if indexed.kind() != NAME || !is_builtin_call(&scopes, index, "len") {
                continue;
            }
            let args = arguments(index);
            let [of] = args.as_slice() else { continue };
            let of = unparen(*of);
            if of.kind() != NAME || of.text() != indexed.text() || !sequence(&scopes, indexed) {
                continue;
            }
            let name = String::from_utf8_lossy(indexed.text()).into_owned();
            cx.report(expr, format!("`{name}[len({name})]` is always out of range and panics"))
                .note(format!("the last element is `{name}[len({name})-1]`"))
                .emit();
        }
    }
}

/// Whether a name refers to a variable or parameter that is known to be a slice, an array
/// or a string.
pub(crate) fn sequence(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let Target::Decl(Decl { kind: DeclKind::Var | DeclKind::Param, ty, value, .. }) = scopes.resolve(name)
    else {
        return false;
    };
    if let Some(ty) = ty {
        return ty.kind() == SLICE_TYPE
            || ty.kind() == ARRAY_TYPE
            || (ty.kind() == TYPE_NAME && ty.text() == b"string");
    }
    let Some(value) = value.map(unparen) else { return false };
    match value.kind() {
        k if k == COMPOSITE_LIT => {
            value.first_child().is_some_and(|t| t.kind() == SLICE_TYPE || t.kind() == ARRAY_TYPE)
        }
        k if k == LITERAL => value.first_token().is_some_and(|t| t.kind() == STRING),
        k if k == CALL_EXPR => {
            is_builtin_call(scopes, value, "make")
                && arguments(value).first().is_some_and(|t| t.kind() == SLICE_TYPE)
        }
        _ => false,
    }
}
