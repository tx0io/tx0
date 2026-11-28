use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::{ClassRef, JType, Java};
use tx0_project::summary::{MemberKind, TypeKind, flag};

use crate::typed::{is_a, never_serializable, superclasses};
use tx0_project::{ProjectContext, ProjectRule, TypeId};
use tx0_rule::{Context, Rule};

use super::info;

/// Serializing an object writes its instance fields that are not `transient`. When a field
/// holds an object of a class that is not `Serializable`, writing it throws
/// `NotSerializableException`, so the class that claims to be serializable is not.
///
/// The class is serializable when it or a type above it implements `Serializable`, across files
/// and through the JDK model (an exception, for example, is serializable through `Throwable`).
/// Many classes inherit `Serializable` without being meant to be written, such as user
/// interface components and locks, so the class must show that it is: it names
/// `Serializable` among its own supertypes or declares a `serialVersionUID`.
/// Reported for fields whose declared type is a concrete class that can never be serialized: a
/// final class, or a class of the project none of whose subclasses is serializable. Classes
/// with `writeObject`, `writeReplace`, `serialPersistentFields` or `Externalizable`, or below a
/// class with `writeObject` or `writeReplace`, decide themselves what is written and are left
/// alone.
pub(crate) struct SerializableFieldNotSerializable(RuleInfo);

impl SerializableFieldNotSerializable {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "field-breaks-serialization",
                Tier::Recommended,
                Level::Warning,
                &["bug"],
                "a serializable class has an instance field whose type can never be serialized",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for SerializableFieldNotSerializable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SerializableFieldNotSerializable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for SerializableFieldNotSerializable {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        if summary.has(flag::INCOMPLETE) {
            return;
        }
        let file = cx.file();
        let mut j = cx.java();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if !matches!(ty.kind, TypeKind::Class | TypeKind::Record)
                || ty.flags & flag::GENERATED_MEMBERS != 0
            {
                continue;
            }
            let members = summary.members_of(ty);
            let custom = members.iter().any(|m| {
                matches!(
                    summary.str(m.name),
                    "writeObject" | "writeReplace" | "writeExternal" | "serialPersistentFields"
                )
            });
            let intended = summary.supers_of(ty).iter().any(|s| {
                let n = summary.str(s.name);
                n == "Serializable" || n.ends_with(".Serializable")
            }) || members
                .iter()
                .any(|m| m.kind == MemberKind::Field && summary.str(m.name) == "serialVersionUID");
            if custom || !intended {
                continue;
            }
            let t = j.cx().own_type(decl);
            let class = ClassRef::Project(t);
            if is_a(&mut j, &class, "java.io.Serializable") != Some(true)
                || is_a(&mut j, &class, "java.io.Externalizable") != Some(false)
                || inherits_custom_form(&mut j, t)
            {
                continue;
            }
            for m in members {
                if m.kind != MemberKind::Field || m.flags & (flag::STATIC | flag::TRANSIENT) != 0 {
                    continue;
                }
                let text = if summary.str(m.generic).is_empty() {
                    summary.str(m.ty)
                } else {
                    summary.str(m.generic)
                };
                let JType::Class(field_class, _) = j.written(file, decl, text) else { continue };
                if j.is(&field_class, "java.lang.Object") || !never_serializable(&mut j, &field_class) {
                    continue;
                }
                let shown = j.simple_name(&field_class);
                let class_name = summary.nested_name(decl);
                let field = summary.str(m.name);
                j.cx()
                    .report(m.anchor, format!("`{class_name}` is serializable, but its field `{field}` holds a `{shown}`, which is not"))
                    .note("writing the object throws `NotSerializableException`; make the field `transient` or its type serializable")
                    .emit();
            }
        }
    }
}

/// Whether a class of the project above `t` decides what is written, with `writeReplace`
/// or `writeObject`, or the chain of superclasses is not known.
fn inherits_custom_form(j: &mut Java<'_, '_>, t: TypeId) -> bool {
    let Some(chain) = superclasses(j, t) else { return true };
    chain.iter().any(|s| match s.class() {
        Some(ClassRef::Project(p)) => {
            let (ps, pd) = j.cx().decl(*p);
            ps.members_of(pd).iter().any(|m| {
                m.kind == MemberKind::Method && matches!(ps.str(m.name), "writeReplace" | "writeObject")
            })
        }
        _ => false,
    })
}
