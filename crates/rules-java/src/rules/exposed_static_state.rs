use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ARRAY_TYPE, DECLARATOR, FIELD_DECL, FINAL_KW, INTERFACE_DECL, NAME, PUBLIC_KW, STATIC_KW,
};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, owner_type};
use crate::scope::type_child;

/// A `public static` field that is not `final`, or a `public static final` array, is
/// global state that any code can change: one caller reassigns the field or overwrites an
/// element, and every other part of the program sees the change, with no way to tell who
/// made it (CWE-500, CWE-582). A `final` field, an unmodifiable list, or an accessor that
/// returns a copy keeps it under the class's control. Arrays of no elements are left
/// alone.
pub(crate) struct ExposedStaticState(RuleInfo);

impl ExposedStaticState {
    pub(crate) fn new() -> Self {
        Self(info(
            "exposed-static-state",
            Tier::Recommended,
            Level::Warning,
            &["smell", "security", "cwe-500", "cwe-582"],
            "a `public static` field can be reassigned, or holds an array whose elements anyone can change",
        ))
    }
}

impl Default for ExposedStaticState {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExposedStaticState {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for field in cx.nodes_of(FIELD_DECL) {
            if owner_type(field).is_some_and(|o| o.kind() == INTERFACE_DECL) {
                continue;
            }
            if !has_modifier(field, PUBLIC_KW) || !has_modifier(field, STATIC_KW) {
                continue;
            }
            let is_final = has_modifier(field, FINAL_KW);
            let array_type = type_child(field).is_some_and(|t| t.kind() == ARRAY_TYPE);
            for declarator in field.children().filter(|d| d.kind() == DECLARATOR) {
                let array = array_type || declarator.child(tx0_java::kind::DIMS).is_some();
                let message = if !is_final {
                    "this `public static` field can be reassigned by any code"
                } else if array && !empty_array(declarator) {
                    "the elements of this `public static final` array can be changed by any code"
                } else {
                    continue;
                };
                let Some(name) = declarator.child(NAME) else { continue };
                cx.report(name, message)
                    .note("make it `final`, or keep it private behind an accessor that returns a copy")
                    .emit();
            }
        }
    }
}

/// Whether a declarator is initialized with an array of no elements, as `new String[0]`
/// or `{}`, which has nothing to change.
fn empty_array(declarator: tx0_syntax::SyntaxNode<'_>) -> bool {
    let Some(init) = declarator.children().last() else { return false };
    let text: Vec<u8> = init.tokens().flat_map(|t| t.text().to_vec()).collect();
    text == b"{}" || text.ends_with(b"[0]") || text.ends_with(b"{}")
}
