use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{
    CLASS_DECL, EXTENDS_CLAUSE, FIELD_DECL, FINAL_KW, METHOD_DECL, MODIFIERS, PROTECTED_KW,
};

use crate::decl;

/// `protected` opens a member to subclasses, and a final class has none. The member is in
/// effect package-private, and the modifier misleads.
///
/// Reported is a protected field, and a protected method not marked `@Override` in a final
/// class without an `extends` clause. The fix removes `protected`, which keeps the access
/// from the same package.
pub(crate) struct ProtectedInFinalClass(RuleInfo);

impl ProtectedInFinalClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "protected-in-final-class",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a final class declares a protected member, though no subclass can exist to use it",
        ))
    }
}

impl Default for ProtectedInFinalClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ProtectedInFinalClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::has_modifier(class, FINAL_KW) {
                continue;
            }
            let extends = class.child(EXTENDS_CLAUSE).is_some();
            for member in decl::members(class) {
                let eligible = member.kind() == FIELD_DECL
                    || (member.kind() == METHOD_DECL
                        && !extends
                        && !decl::annotated(member, "Override")
                        && !matches!(decl::name(member), Some(b"finalize" | b"clone")));
                if !eligible {
                    continue;
                }
                let Some(keyword) =
                    member.child(MODIFIERS).and_then(|m| m.child_tokens().find(|t| t.kind() == PROTECTED_KW))
                else {
                    continue;
                };
                let after = keyword.next_token().map_or(keyword.text_range().end, |n| n.text_range().start);
                found.push((member, keyword, after));
            }
        }
        for (member, keyword, after) in found {
            let edit =
                Edit { span: Span::new(keyword.text_range().start, after), replacement: String::new() };
            let _ = member;
            let range = keyword.text_range();
            let symbol = crate::symbol(keyword.parent());
            cx.report_span(
                Span::new(range.start, range.end),
                symbol,
                "a final class has no subclass to use this protected member",
            )
            .fix(Applicability::Safe, "remove protected", vec![edit])
            .emit();
        }
    }
}
