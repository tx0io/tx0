use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, NAME, TYPE_NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, is_builtin_call, unparen};

/// `string(n)` with an integer `n`: a conversion from an integer to a string does not
/// format the number but makes the character with that code point, so `string(65)` is
/// `"A"` and `string(-1)` is `"�"`. `strconv.Itoa(n)` gives the digits; `string(rune(n))`
/// says that a character was meant.
///
/// The operand must be a variable or parameter of this file declared with one of the
/// integer types `int`, `int8`, `int16`, `int64`, `uint`, `uint16`, `uint32`, `uint64` or
/// `uintptr`, and `string` the predeclared type. `byte` and `rune`, which name characters,
/// are left alone, and so are `uint8` and `int32`, which are the same types.
pub(crate) struct StringOfInt(RuleInfo);

impl StringOfInt {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-of-int",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an integer is converted to a string, which makes a character rather than its digits",
        ))
    }
}

impl Default for StringOfInt {
    fn default() -> Self {
        Self::new()
    }
}

/// The integer types other than `byte` and `rune` and their aliases `uint8` and `int32`.
const INTEGERS: [&[u8]; 9] =
    [b"int", b"int8", b"int16", b"int64", b"uint", b"uint16", b"uint32", b"uint64", b"uintptr"];

impl Rule for StringOfInt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !is_builtin_call(&scopes, call, "string") {
                continue;
            }
            let args = arguments(call);
            let [operand] = args.as_slice() else { continue };
            let operand = unparen(*operand);
            if operand.kind() != NAME {
                continue;
            }
            let Target::Decl(Decl { kind: DeclKind::Var | DeclKind::Param, ty: Some(ty), .. }) =
                scopes.resolve(operand)
            else {
                continue;
            };
            let builtin = ty.kind() == TYPE_NAME
                && ty.children().next().is_none()
                && INTEGERS.contains(&ty.text())
                && scopes.resolve_type_name(ty) == Target::Builtin(builtin_name(ty.text()));
            if !builtin {
                continue;
            }
            let name = String::from_utf8_lossy(operand.text()).into_owned();
            let ty = String::from_utf8_lossy(ty.text()).into_owned();
            cx.report(call, format!("`string({name})` makes the character with code point `{name}`, not its digits"))
                .note(format!("`{name}` is an `{ty}`; use `strconv.Itoa` for the digits or `string(rune({name}))` for a character"))
                .emit();
        }
    }
}

fn builtin_name(text: &[u8]) -> &'static str {
    crate::scope::BUILTINS.iter().copied().find(|b| b.as_bytes() == text).unwrap_or("")
}
