use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::{ClassRef, JType};
use tx0_project::summary::{SuperKind, flag};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `class Repo extends Base implements Closeable` where `Base` already implements `Closeable`,
/// or `implements List, Collection`, names an interface twice: once directly, once through
/// another supertype. Removing the direct mention changes nothing. Supertypes are resolved
/// across files and through the JDK model.
pub(crate) struct InterfaceRepeatedFromSupertype(RuleInfo);

impl InterfaceRepeatedFromSupertype {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "interface-repeated-from-supertype",
                Tier::All,
                Level::Note,
                &["smell"],
                "a type names an interface that another of its supertypes already brings",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for InterfaceRepeatedFromSupertype {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InterfaceRepeatedFromSupertype {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for InterfaceRepeatedFromSupertype {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        if summary.has(flag::INCOMPLETE) {
            return;
        }
        let mut j = cx.java();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            let written = summary.supers_of(ty);
            if written.len() < 2 && !(written.len() == 1 && written[0].kind == SuperKind::Implements) {
                continue;
            }
            let t = j.cx().own_type(decl);
            let own = j.own(t);
            let Some(supers) = j.supertypes(&own) else { continue };
            let named: Vec<ClassRef> = supers.iter().filter_map(JType::class).cloned().collect();
            let mut done = false;
            for i in &named {
                if done || !j.is_interface(i) {
                    continue;
                }
                for other in &named {
                    if other == i
                        || j.is(other, "java.lang.Object")
                        || j.is(other, "java.lang.Enum")
                        || j.is(other, "java.lang.Record")
                    {
                        continue;
                    }
                    if j.is_subclass(other, i) == Some(true) {
                        let (a, b) = (j.simple_name(i), j.simple_name(other));
                        let class_name = summary.nested_name(decl);
                        j.cx()
                            .report(
                                ty.anchor,
                                format!("`{class_name}` names `{a}`, which `{b}` already brings"),
                            )
                            .emit();
                        done = true;
                        break;
                    }
                }
            }
        }
    }
}
