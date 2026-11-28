use crate::typed::{has_extends, plain_class, superclasses};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

/// Each class above another adds state and behaviour that a reader of the subclass must know.
/// The depth counts the superclasses up to `Object`, not counted, across files and through the
/// JDK model; a class with a superclass outside both is skipped. The limit is `max_depth`
/// (default 5).
pub(crate) struct DeepInheritance(RuleInfo);

impl DeepInheritance {
    pub(crate) fn new() -> Self {
        Self(
            super::support::info_with(
                "deep-class-hierarchy",
                Tier::All,
                Level::Note,
                &["maintainability"],
                "a class has more superclasses than the configured limit",
                &[(
                    "max_depth",
                    tx0_config::ParamValue::Integer(5),
                    "the most superclasses a class may have, `Object` not counted",
                )],
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for DeepInheritance {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeepInheritance {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for DeepInheritance {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let max = usize::try_from(cx.integer("max_depth")).unwrap_or(0);
        let summary = cx.summary();
        let mut j = cx.java();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if !plain_class(summary, decl) || !has_extends(summary, decl) {
                continue;
            }
            let t = j.cx().own_type(decl);
            let Some(chain) = superclasses(&mut j, t) else { continue };
            let depth = chain.len().saturating_sub(1);
            if depth <= max {
                continue;
            }
            let class_name = summary.nested_name(decl);
            j.cx()
                .report(
                    ty.anchor,
                    format!("`{class_name}` has {depth} superclasses above it, more than {max}"),
                )
                .emit();
        }
    }
}
