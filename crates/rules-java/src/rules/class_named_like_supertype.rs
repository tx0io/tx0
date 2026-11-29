use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::JType;
use tx0_project::summary::flag;
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;
use crate::typed::is_nested;

/// `class Message extends com.mail.Message` makes every mention of `Message` in the file and
/// its users depend on imports to tell the two apart, and a wrong import compiles while
/// meaning the other type. Supertypes are resolved across files and through the JDK model.
/// A supertype nested in another type, as `Processor.Factory`, is always named with its outer
/// type, so a `Factory` that implements it is left alone.
pub(crate) struct ClassNamedLikeSupertype(RuleInfo);

impl ClassNamedLikeSupertype {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "type-named-like-its-supertype",
                Tier::Recommended,
                Level::Note,
                &["smell"],
                "a type has the same simple name as one of its supertypes",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for ClassNamedLikeSupertype {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassNamedLikeSupertype {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for ClassNamedLikeSupertype {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        if summary.has(flag::INCOMPLETE) {
            return;
        }
        let mut j = cx.java();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            let name = summary.str(ty.name);
            let alike =
                summary.supers_of(ty).iter().any(|s| summary.str(s.name).rsplit('.').next() == Some(name));
            if !alike {
                continue;
            }
            let t = j.cx().own_type(decl);
            let own = j.own(t);
            let Some(supers) = j.supertypes(&own) else { continue };
            for s in supers.iter().filter_map(JType::class) {
                if j.simple_name(s) == name && !is_nested(&mut j, s) {
                    let q = j.qualified(s);
                    j.cx()
                        .report(ty.anchor, format!("`{name}` has the simple name of its supertype `{q}`"))
                        .emit();
                    break;
                }
            }
        }
    }
}
