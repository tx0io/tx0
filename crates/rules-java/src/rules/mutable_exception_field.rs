use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    CLASS_DECL, DECLARATOR, EXTENDS_CLAUSE, FIELD_DECL, FINAL_KW, NAME, STATIC_KW, TRANSIENT_KW,
};

use crate::decl;

/// An exception records what went wrong at the moment it was thrown. A field that can be
/// changed afterwards lets a handler, or another thread, rewrite that record.
///
/// Reported is an instance field without `final` in a class that extends a class whose
/// name ends in `Exception` or `Error`, or is `Throwable`.
pub(crate) struct MutableExceptionField(RuleInfo);

impl MutableExceptionField {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutable-exception-field",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an exception class has a field that is not final, so the exception can change while it is being handled",
        ))
    }
}

impl Default for MutableExceptionField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutableExceptionField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let throwable = class
                .child(EXTENDS_CLAUSE)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter_map(decl::simple_name)
                .any(|n| n.ends_with(b"Exception") || n.ends_with(b"Error") || n == b"Throwable");
            if !throwable {
                continue;
            }
            for field in decl::members(class).filter(|m| m.kind() == FIELD_DECL) {
                if decl::has_modifier(field, FINAL_KW)
                    || decl::has_modifier(field, STATIC_KW)
                    || decl::has_modifier(field, TRANSIENT_KW)
                {
                    continue;
                }
                if let Some(name) =
                    field.children().find(|d| d.kind() == DECLARATOR).and_then(|d| d.child(NAME))
                {
                    found.push(name);
                }
            }
        }
        for name in found {
            cx.report(name, "this field of an exception can change after it is thrown").emit();
        }
    }
}
