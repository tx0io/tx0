use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::summary::{MemberKind, TypeKind, flag};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;
use crate::hierarchy::superclass;

/// A field with the name of a field the class inherits hides it (JLS 8.3): code in the
/// subclass reads its own field, code in the superclass the inherited one, and the two
/// drift apart. Fields are not virtual, so which one an expression means depends on the
/// static type it is accessed through.
///
/// Reported are instance fields hiding an instance field of a superclass declared in the
/// project that the subclass inherits: not private, and for a package-private field only
/// within the same package. Static fields, which are often redeclared on purpose, and
/// interface constants are left alone.
pub(crate) struct FieldHidesInheritedField(RuleInfo);

impl FieldHidesInheritedField {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "field-hides-inherited-field",
                Tier::Recommended,
                Level::Warning,
                &["smell", "maintainability"],
                "an instance field reuses the name of an instance field inherited from a superclass",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for FieldHidesInheritedField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FieldHidesInheritedField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for FieldHidesInheritedField {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if ty.kind != TypeKind::Class {
                continue;
            }
            let fields: Vec<_> = summary
                .members_of(ty)
                .iter()
                .filter(|m| m.kind == MemberKind::Field && m.flags & flag::STATIC == 0)
                .collect();
            if fields.is_empty() {
                continue;
            }
            let package = summary.str(summary.module);
            let mut at = cx.own_type(decl);
            let mut seen = vec![at];
            while let Some(up) = superclass(cx, at) {
                if seen.contains(&up) || seen.len() > 64 {
                    break;
                }
                seen.push(up);
                let (s, d) = cx.decl(up);
                let same_package = s.str(s.module) == package;
                for field in &fields {
                    let name = summary.str(field.name);
                    let hidden = s.members_of(d).iter().find(|m| {
                        m.kind == MemberKind::Field
                            && m.flags & (flag::STATIC | flag::PRIVATE) == 0
                            && (same_package || m.flags & (flag::PUBLIC | flag::PROTECTED) != 0)
                            && s.str(m.name) == name
                    });
                    if hidden.is_some() {
                        let base = s.nested_name(up.decl);
                        cx.report(
                            field.anchor,
                            format!("the field `{name}` hides the field of the same name in `{base}`"),
                        )
                        .note("code in each class reads its own field, so the two can hold different values")
                        .emit();
                    }
                }
                at = up;
            }
        }
    }
}
