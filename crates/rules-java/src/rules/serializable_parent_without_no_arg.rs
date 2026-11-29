use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::ClassRef;
use tx0_project::summary::{MemberKind, TypeKind, flag};

use crate::typed::{has_extends, is_a, superclasses};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// Deserializing an object runs the constructor without parameters of its nearest superclass
/// that is not `Serializable`, to initialize the fields of that part. When that superclass
/// declares constructors and none of them takes no parameters, or the one that does is private,
/// reading the object fails with `InvalidClassException`.
///
/// The chain of superclasses is followed across files; the superclass in question must be a
/// class of the project.
pub(crate) struct SerializableParentWithoutNoArg(RuleInfo);

impl SerializableParentWithoutNoArg {
    pub(crate) fn new() -> Self {
        Self(info(
            "unreadable-serialized-subclass",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a serializable class extends a non-serializable class that has no constructor without parameters",
        )
        .at_depth(tx0_config::Depth::Project))
    }
}

impl Default for SerializableParentWithoutNoArg {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SerializableParentWithoutNoArg {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for SerializableParentWithoutNoArg {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        if summary.has(flag::INCOMPLETE) {
            return;
        }
        let mut j = cx.java();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if ty.kind != TypeKind::Class
                || ty.flags & flag::GENERATED_MEMBERS != 0
                || !has_extends(summary, decl)
            {
                continue;
            }
            let t = j.cx().own_type(decl);
            if is_a(&mut j, &ClassRef::Project(t), "java.io.Serializable") != Some(true) {
                continue;
            }
            let Some(chain) = superclasses(&mut j, t) else { continue };
            let mut first = None;
            for s in &chain {
                let Some(c) = s.class().cloned() else { break };
                if is_a(&mut j, &c, "java.io.Serializable") == Some(false) {
                    first = Some(c);
                    break;
                }
            }
            let Some(ClassRef::Project(parent)) = first else { continue };
            let (ps, pd) = j.cx().decl(parent);
            if pd.flags & flag::GENERATED_MEMBERS != 0 || ps.has(flag::INCOMPLETE) {
                continue;
            }
            let ctors: Vec<_> =
                ps.members_of(pd).iter().filter(|m| m.kind == MemberKind::Constructor).collect();
            if ctors.is_empty() {
                continue;
            }
            let usable = ctors.iter().any(|m| ps.params_of(m).is_empty() && m.flags & flag::PRIVATE == 0);
            if usable {
                continue;
            }
            let parent_name = ps.nested_name(parent.decl);
            let class_name = summary.nested_name(decl);
            j.cx()
                .report(ty.anchor, format!("`{class_name}` is serializable, but its superclass `{parent_name}` is not and has no usable constructor without parameters"))
                .note("deserialization calls that constructor and fails with `InvalidClassException`")
                .emit();
        }
    }
}
