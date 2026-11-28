use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{
    CLASS_DECL, DECLARATOR, FIELD_DECL, FINAL_KW, LITERAL, MODIFIERS, PRIMITIVE_TYPE, STATIC_KW,
};

/// `private final int limit = 10;` is the same value in every object, yet each object has
/// its own field for it. As `static final`, it is one constant, and the compiler can inline
/// it.
///
/// Reported is a `final` field that is not `static`, of a primitive type or `String`, with
/// a literal as its initializer, in a class. The fix adds `static`; it is a suggestion,
/// since reflection or serialization may expect an instance field.
pub(crate) struct InstanceConstantField(RuleInfo);

impl InstanceConstantField {
    pub(crate) fn new() -> Self {
        Self(info(
            "instance-constant-field",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a final instance field is initialized with a literal, so every instance carries a copy of a constant",
        ))
    }
}

impl Default for InstanceConstantField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InstanceConstantField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for field in cx.nodes_of(FIELD_DECL) {
            if crate::decl::owner_type(field).is_none_or(|o| o.kind() != CLASS_DECL) {
                continue;
            }
            if !crate::decl::has_modifier(field, FINAL_KW) || crate::decl::has_modifier(field, STATIC_KW) {
                continue;
            }
            let Some(ty) = crate::scope::type_child(field) else { continue };
            let simple = ty.kind() == PRIMITIVE_TYPE || ty.text() == b"String";
            let declarators: Vec<_> = field.children().filter(|d| d.kind() == DECLARATOR).collect();
            let literal = declarators.iter().all(|d| {
                d.child(tx0_java::kind::DIMS).is_none()
                    && super::support::initializer(*d).is_some_and(|i| {
                        i.kind() == LITERAL
                            && i.first_token().is_none_or(|t| t.kind() != tx0_java::kind::NULL_KW)
                    })
            });
            let serial = declarators
                .iter()
                .any(|d| d.child(tx0_java::kind::NAME).is_some_and(|n| n.text() == b"serialVersionUID"));
            if simple
                && literal
                && !declarators.is_empty()
                && !serial
                && let Some(final_kw) =
                    field.child(MODIFIERS).and_then(|m| m.child_tokens().find(|t| t.kind() == FINAL_KW))
            {
                found.push((field, final_kw.text_range().start));
            }
        }
        for (field, at) in found {
            let edit = Edit { span: Span::new(at, at), replacement: "static ".to_owned() };
            cx.report(field, "every instance holds its own copy of this constant")
                .fix(Applicability::Unsafe, "make the field static", vec![edit])
                .emit();
        }
    }
}
