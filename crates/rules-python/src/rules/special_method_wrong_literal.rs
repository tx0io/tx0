use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    FALSE_KW, FLOAT, FUNCTION_DEF, INT, LITERAL, MINUS, NONE_KW, RETURN_STMT, STRING_LIT, TRUE_KW, UNARY_EXPR,
};
use tx0_rule::{Context, Rule};

use crate::defs::{class_of, name, own_nodes};
use crate::syntax::{plain_string, unparen};

use super::info;

/// Python checks what some special methods return: `__bool__` must give a `bool`, `__len__`,
/// `__index__` and `__hash__` an `int` (and `__len__` one that is not negative), `__str__`,
/// `__repr__` and `__format__` a `str`, `__bytes__` a `bytes`. A literal of another type makes
/// `bool(x)`, `len(x)`, `str(x)` and friends raise `TypeError`.
pub(crate) struct SpecialMethodWrongLiteral(RuleInfo);

impl SpecialMethodWrongLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "special-method-wrong-literal",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a special method returns a literal of a type Python rejects for it, such as a string from `__len__`",
        ))
    }
}

impl Default for SpecialMethodWrongLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SpecialMethodWrongLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("def __") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            if class_of(def).is_none() {
                continue;
            }
            let expected = match name(def) {
                Some(b"__bool__") => "bool",
                Some(b"__len__" | b"__index__" | b"__hash__" | b"__length_hint__") => "int",
                Some(b"__str__" | b"__repr__" | b"__format__") => "str",
                Some(b"__bytes__") => "bytes",
                _ => continue,
            };
            for stmt in own_nodes(def).filter(|n| n.kind() == RETURN_STMT) {
                let Some(value) = stmt.first_child().map(unparen) else { continue };
                let Some(actual) = literal_type(value) else { continue };
                let counts = matches!(name(def), Some(b"__len__" | b"__length_hint__"));
                let fits = match expected {
                    "int" => matches!(actual, "int" | "bool") || actual == "negative int" && !counts,
                    other => other == actual,
                };
                if !fits {
                    cx.report(
                        value,
                        format!(
                            "`{}` must return {expected}, not this {actual}",
                            String::from_utf8_lossy(name(def).unwrap_or(b""))
                        ),
                    )
                    .emit();
                }
            }
        }
    }
}

/// The type of a literal, with negative integers apart.
fn literal_type(value: tx0_syntax::SyntaxNode<'_>) -> Option<&'static str> {
    if value.kind() == STRING_LIT {
        return plain_string(value).map(|bytes| if bytes { "bytes" } else { "str" });
    }
    if value.kind() == UNARY_EXPR && value.first_token().is_some_and(|t| t.kind() == MINUS) {
        let inner = value.first_child()?;
        return (inner.kind() == LITERAL
            && inner.first_token().is_some_and(|t| t.kind() == INT)
            && inner.text() != b"0")
            .then_some("negative int");
    }
    if value.kind() != LITERAL {
        return None;
    }
    match value.first_token()?.kind() {
        k if k == INT => Some("int"),
        k if k == FLOAT => Some("float"),
        k if k == TRUE_KW || k == FALSE_KW => Some("bool"),
        k if k == NONE_KW => Some("None"),
        _ => None,
    }
}
