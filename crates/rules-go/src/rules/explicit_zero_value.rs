use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{EQ, EXPR_LIST, IDENT, TYPE_NAME, VAR_SPEC};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Scopes, Target};

/// `var count int = 0`: a variable declared with a type starts as the zero value of that
/// type, so `var count int` says the same.
///
/// Reported is a `var` declaration of one name with a predeclared type and the zero value
/// of that type: `0` for the numeric types, `""` for `string`, `false` for `bool`. The fix
/// removes the value and is safe.
pub(crate) struct ExplicitZeroValue(RuleInfo);

impl ExplicitZeroValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "explicit-zero-value",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a variable is declared with a type and the zero value it would have anyway",
        ))
    }
}

impl Default for ExplicitZeroValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitZeroValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("var ") {
            return;
        }
        let scopes = Scopes::of(cx);
        for spec in cx.nodes_of(VAR_SPEC) {
            if spec.child_tokens().filter(|t| t.kind() == IDENT).count() != 1 {
                continue;
            }
            let children: Vec<_> = spec.children().collect();
            let [ty, values] = children[..] else { continue };
            if ty.kind() != TYPE_NAME || values.kind() != EXPR_LIST || values.children().count() != 1 {
                continue;
            }
            let Target::Builtin(name) = scopes.resolve_type_name(ty) else { continue };
            let value = values.text();
            let zero = match name {
                "string" => value == b"\"\"" || value == b"``",
                "bool" => value == b"false",
                "int" | "int8" | "int16" | "int32" | "int64" | "uint" | "uint8" | "uint16" | "uint32"
                | "uint64" | "uintptr" | "byte" | "rune" | "float32" | "float64" => value == b"0",
                _ => false,
            };
            if !zero || !matches!(scopes.resolve_type_name(ty), Target::Builtin(_)) {
                continue;
            }
            let Some(eq) = spec.child_token(EQ) else { continue };
            let span = Span::new(ty.text_range().end, values.text_range().end);
            let _ = eq;
            cx.report(
                values,
                format!("`{name}` variables start as `{}` already", String::from_utf8_lossy(value)),
            )
            .fix(Applicability::Safe, "remove the value", vec![Edit { span, replacement: String::new() }])
            .emit();
        }
    }
}
