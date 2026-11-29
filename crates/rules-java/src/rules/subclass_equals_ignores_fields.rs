use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::ClassRef;
use tx0_project::summary::{MemberKind, flag};

use crate::typed::{declared, has_extends, plain_class, superclasses};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// When `Point` defines `equals` over `x` and `y` and `ColorPoint extends Point` adds a `color`
/// field without its own `equals`, a red and a blue point at the same place are equal: the
/// inherited `equals` does not know the new field.
///
/// Reported for a concrete class that declares instance fields (not `static`, not
/// `transient`) and no `equals`, when the nearest class above it that defines `equals(Object)`
/// is a class of the project other than `Object`, across files.
pub(crate) struct SubclassEqualsIgnoresFields(RuleInfo);

impl SubclassEqualsIgnoresFields {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "subclass-fields-ignored-by-equals",
                Tier::Strict,
                Level::Warning,
                &["bug"],
                "a subclass adds instance fields but inherits an `equals` that cannot compare them",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for SubclassEqualsIgnoresFields {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SubclassEqualsIgnoresFields {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for SubclassEqualsIgnoresFields {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if !plain_class(summary, decl) || ty.flags & flag::ABSTRACT != 0 || !has_extends(summary, decl) {
                continue;
            }
            let fields: Vec<&str> = summary
                .members_of(ty)
                .iter()
                .filter(|m| {
                    m.kind == MemberKind::Field
                        && m.flags & (flag::STATIC | flag::TRANSIENT | flag::IMPLICIT) == 0
                })
                .map(|m| summary.str(m.name))
                .collect();
            if fields.is_empty() || declared(summary, decl, "equals", 1).is_some() {
                continue;
            }
            let t = j.cx().own_type(decl);
            let Some(chain) = superclasses(&mut j, t) else { continue };
            let mut owner = None;
            for s in &chain {
                match s.class() {
                    Some(ClassRef::Project(p)) => {
                        let (ps, pd) = j.cx().decl(*p);
                        if pd.flags & flag::GENERATED_MEMBERS != 0 {
                            break;
                        }
                        if let Some(m) = declared(ps, p.decl, "equals", 1) {
                            if m.flags & flag::ABSTRACT == 0 && ps.str(ps.params_of(m)[0]).ends_with("Object")
                            {
                                owner = Some(*p);
                            }
                            break;
                        }
                    }
                    _ => break,
                }
            }
            let Some(owner) = owner else { continue };
            let (os, _) = j.cx().decl(owner);
            let owner_name = os.nested_name(owner.decl);
            let class_name = summary.nested_name(decl);
            let shown = fields.iter().take(3).map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", ");
            j.cx()
                .report(ty.anchor, format!("`{class_name}` adds {shown} but inherits `equals` from `{owner_name}`, which ignores them"))
                .note("objects that differ only in the new fields compare equal")
                .emit();
        }
    }
}
