use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARROW, FUNCTION_DEF, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::Element;

use crate::defs::own_nodes;
use crate::types::{fits, literal_type};

use super::info;

/// A return annotation of a builtin type such as `int`, `str`, `bool` or `None` promises callers
/// what they get; `return "0"` in a function annotated `-> int` breaks that promise on that path.
/// Only literals and plain builtin annotations are compared, with the numeric promotions of
/// the typing rules (an `int` is fine where `float` is promised).
pub(crate) struct ReturnContradictsAnnotation(RuleInfo);

impl ReturnContradictsAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-contradicts-annotation",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a function returns a literal whose type contradicts its return annotation, such as a string from a function annotated `-> int`",
        ))
    }
}

impl Default for ReturnContradictsAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnContradictsAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("->") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(annotation) = def
                .elements()
                .skip_while(|e| !matches!(e, Element::Token(t) if t.kind() == ARROW))
                .find_map(Element::into_node)
            else {
                continue;
            };
            let Ok(expected) = std::str::from_utf8(annotation.text()) else { continue };
            if !matches!(
                expected,
                "int"
                    | "str"
                    | "bool"
                    | "float"
                    | "bytes"
                    | "None"
                    | "list"
                    | "dict"
                    | "set"
                    | "tuple"
                    | "complex"
            ) {
                continue;
            }
            if crate::defs::is_generator(def) {
                continue;
            }
            for stmt in own_nodes(def).filter(|n| n.kind() == RETURN_STMT) {
                let Some(value) = stmt.first_child() else { continue };
                let Some(actual) = literal_type(value) else { continue };
                if !fits(actual, expected) {
                    cx.report(
                        value,
                        format!("this returns {actual} where the annotation promises `{expected}`"),
                    )
                    .emit();
                }
            }
        }
    }
}
