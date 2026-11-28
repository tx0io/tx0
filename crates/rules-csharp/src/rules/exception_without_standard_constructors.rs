use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BASE_LIST, BASE_TYPE, CLASS_DECL, CONSTRUCTOR_DECL, NAME, PARAM, PARAM_LIST, PUBLIC_KW, STATIC_KW,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, members, name_text};
use crate::types::{type_child, type_text};

use super::info;

/// Code that wraps or rethrows exceptions expects every exception type to offer a
/// parameterless constructor, one taking a message, and one taking a message and an inner
/// exception. A type without them forces callers to drop the message or the cause. The rule
/// reports public classes deriving from a type named `...Exception` that declare constructors
/// but not all three; classes with a primary constructor are left alone.
pub(crate) struct ExceptionWithoutStandardConstructors(RuleInfo);

impl ExceptionWithoutStandardConstructors {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-without-standard-constructors",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a public exception class lacks one of the usual constructors: none, a message, or a message and an inner exception",
        ))
    }
}

impl Default for ExceptionWithoutStandardConstructors {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptionWithoutStandardConstructors {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Exception"]) {
            return;
        }
        for class in cx.nodes_of(CLASS_DECL) {
            if !has_modifier(class, PUBLIC_KW) || class.child(PARAM_LIST).is_some() {
                continue;
            }
            let Some(base) =
                class.child(BASE_LIST).and_then(|l| l.children().find(|b| b.kind() == BASE_TYPE))
            else {
                continue;
            };
            if !type_child(base).map(type_text).is_some_and(|t| t.ends_with("Exception")) {
                continue;
            }
            let shapes: Vec<Vec<String>> = members(class)
                .filter(|m| m.kind() == CONSTRUCTOR_DECL && !has_modifier(*m, STATIC_KW))
                .map(|c| {
                    c.child(PARAM_LIST)
                        .into_iter()
                        .flat_map(tx0_syntax::SyntaxNode::children)
                        .filter(|p| p.kind() == PARAM)
                        .map(|p| type_child(p).map(type_text).unwrap_or_default())
                        .collect()
                })
                .collect();
            if shapes.is_empty() {
                continue;
            }
            let has = |want: &[&str]| {
                shapes.iter().any(|s| s.iter().map(|t| t.trim_end_matches('?')).eq(want.iter().copied()))
            };
            let missing: Vec<&str> = [
                (has(&[]), "()"),
                (has(&["string"]), "(string)"),
                (
                    has(&["string", "Exception"]) || has(&["string", "System.Exception"]),
                    "(string, Exception)",
                ),
            ]
            .into_iter()
            .filter(|(present, _)| !present)
            .map(|(_, shape)| shape)
            .collect();
            if !missing.is_empty() {
                let name = name_text(class);
                cx.report(
                    class.child(NAME).unwrap_or(class),
                    format!("`{name}` has no constructor {}", missing.join(", ")),
                )
                .emit();
            }
        }
    }
}
