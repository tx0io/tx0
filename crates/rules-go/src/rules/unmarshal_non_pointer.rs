use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ARRAY_TYPE, CALL_EXPR, COMPOSITE_LIT, MAP_TYPE, NAME, SLICE_TYPE, STRUCT_TYPE, TYPE_NAME, TYPE_SPEC,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, called, is_builtin_call, method_call, unparen};

/// `json.Unmarshal(data, cfg)` with a struct `cfg`: decoding stores into what its target
/// points to, so a target that is not a pointer cannot receive anything, and the call
/// returns an `InvalidUnmarshalError` without decoding. A map or slice passed by value
/// fails the same way. `&cfg` was meant.
///
/// Checked are `Unmarshal` of `encoding/json` and `encoding/xml`, and the method `Decode`
/// called directly on `NewDecoder(...)` of those packages or of `encoding/gob`, resolved
/// through the imports. The target must be a variable of this file whose declaration
/// shows a type that is not a pointer: a struct, map, slice or array type, a predeclared
/// type such as `string`, or a type of this file declared as one of those; or a value that
/// is a composite literal or a `make` of a map or slice.
pub(crate) struct UnmarshalNonPointer(RuleInfo);

impl UnmarshalNonPointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "unmarshal-non-pointer",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "data is decoded into a value that is not a pointer, which cannot receive it",
        ))
    }
}

impl Default for UnmarshalNonPointer {
    fn default() -> Self {
        Self::new()
    }
}

const PACKAGES: [&[u8]; 3] = [b"encoding/json", b"encoding/xml", b"encoding/gob"];

impl Rule for UnmarshalNonPointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !PACKAGES.iter().any(|p| scope::imports(cx.tree(), p)) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let target = match called(&scopes, call) {
                Some((package, b"Unmarshal")) if PACKAGES.contains(&package) => {
                    arguments(call).get(1).copied()
                }
                _ => match method_call(call) {
                    Some((decoder, b"Decode")) => {
                        let decoder = unparen(decoder);
                        let made = matches!(called(&scopes, decoder), Some((p, b"NewDecoder")) if PACKAGES.contains(&p));
                        if !made {
                            continue;
                        }
                        arguments(call).first().copied()
                    }
                    _ => continue,
                },
            };
            let Some(target) = target.map(unparen) else { continue };
            if target.kind() != NAME || !by_value(&scopes, target) {
                continue;
            }
            let name = String::from_utf8_lossy(target.text()).into_owned();
            cx.report(target, format!("`{name}` is not a pointer, so nothing can be decoded into it"))
                .note(format!("pass `&{name}`"))
                .emit();
        }
    }
}

/// Whether a name refers to a variable whose declaration shows a non-pointer type.
fn by_value(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let Target::Decl(Decl { kind: DeclKind::Var, ty, value, .. }) = scopes.resolve(name) else {
        return false;
    };
    if let Some(ty) = ty {
        return value_type(scopes, ty);
    }
    let Some(value) = value.map(unparen) else { return false };
    if value.kind() == COMPOSITE_LIT {
        return value.first_child().is_some_and(|t| value_type(scopes, t));
    }
    is_builtin_call(scopes, value, "make")
        && arguments(value).first().is_some_and(|t| t.kind() == MAP_TYPE || t.kind() == SLICE_TYPE)
}

/// Whether a written type is known not to be a pointer or an interface.
fn value_type(scopes: &Scopes<'_>, ty: SyntaxNode<'_>) -> bool {
    match ty.kind() {
        k if [STRUCT_TYPE, MAP_TYPE, SLICE_TYPE, ARRAY_TYPE].contains(&k) => true,
        k if k == TYPE_NAME => match scopes.resolve_type_name(ty) {
            Target::Builtin(name) => !matches!(name, "any" | "error" | "comparable"),
            Target::Decl(Decl { kind: DeclKind::Type, node, .. }) if node.kind() == TYPE_SPEC => node
                .children()
                .last()
                .is_some_and(|t| [STRUCT_TYPE, MAP_TYPE, SLICE_TYPE, ARRAY_TYPE].contains(&t.kind())),
            _ => false,
        },
        _ => false,
    }
}
