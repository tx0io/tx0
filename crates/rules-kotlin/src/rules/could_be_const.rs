use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A `const val` is inlined at compile time and can be used in annotations. A top-level or
/// object `val` that is initialized with a number, boolean, character or string literal and
/// has no getter, delegate or annotation can be one.
pub(crate) struct CouldBeConst(RuleInfo);

impl CouldBeConst {
    pub(crate) fn new() -> Self {
        Self(info(
            "val-could-be-const",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `val` in an object or at the top level holds a literal and could be a `const val`",
        ))
    }
}

impl Default for CouldBeConst {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CouldBeConst {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Scripts cannot declare constants.
        if std::path::Path::new(cx.path()).extension().is_some_and(|e| e.eq_ignore_ascii_case("kts")) {
            return;
        }
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if is_local(decl)
                || decl.child_token(VAL_KW).is_none()
                || has_modifier(decl, CONST_KW)
                || has_modifier(decl, OVERRIDE_KW)
                || has_modifier(decl, OPEN_KW)
                || has_modifier(decl, ACTUAL_KW)
                || !annotations(decl).is_empty()
                || decl.child(PROPERTY_ACCESSOR).is_some()
                || decl.child(PROPERTY_DELEGATE).is_some()
                || decl.child(RECEIVER_TYPE).is_some()
            {
                continue;
            }
            match enclosing_class(decl) {
                None => {}
                Some(class) if class.kind() == OBJECT_DECL => {}
                _ => continue,
            }
            let Some(value) = initializer(decl) else { continue };
            let literal = is_literal(value, &[INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL, TRUE_KW, FALSE_KW])
                || int_value(value).is_some() && value.kind() == PREFIX_EXPR
                || string_value(value).is_some();
            if !literal {
                continue;
            }
            let declared = declared_type(decl).and_then(type_name);
            if declared.is_some_and(|t| {
                !matches!(
                    t,
                    "Int" | "Long" | "Short" | "Byte" | "Double" | "Float" | "Boolean" | "Char" | "String"
                )
            }) {
                continue;
            }
            let Some(keyword) = decl.child_token(VAL_KW) else { continue };
            let at = keyword.text_range().start;
            let Some(name) = decl.child(NAME) else { continue };
            let edit = tx0_diagnostics::Edit {
                span: tx0_diagnostics::Span::new(at, at),
                replacement: "const ".to_owned(),
            };
            cx.report(name, format!("`{}` holds a literal and could be `const`", text(name)))
                .fix(Applicability::Safe, "make it `const`", vec![edit])
                .emit();
        }
    }
}
