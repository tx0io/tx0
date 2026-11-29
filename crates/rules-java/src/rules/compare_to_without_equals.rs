use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::ClassRef;
use tx0_project::summary::flag;

use crate::typed::{declared, is_a, plain_class, superclasses};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// A class whose `compareTo` returns 0 for two distinct objects while `equals` is the identity
/// of `Object` behaves differently in sorted and hashed collections: a `TreeSet` treats the two
/// as one element, a `HashSet` keeps both. The contract of `Comparable` strongly recommends
/// that natural ordering agrees with `equals`.
///
/// Reported at `compareTo` of a class that implements `Comparable`, across files, when no
/// class above it up to `Object` defines `equals`; all of them must be classes of the project.
pub(crate) struct CompareToWithoutEquals(RuleInfo);

impl CompareToWithoutEquals {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "compare-to-without-equals",
                Tier::Strict,
                Level::Warning,
                &["bug"],
                "a class defines `compareTo` while neither it nor a class above it defines `equals`",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for CompareToWithoutEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareToWithoutEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for CompareToWithoutEquals {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if !plain_class(summary, decl) {
                continue;
            }
            let Some(compare) = declared(summary, decl, "compareTo", 1) else { continue };
            if compare.flags & (flag::ABSTRACT | flag::STATIC) != 0
                || declared(summary, decl, "equals", 1).is_some()
            {
                continue;
            }
            let t = j.cx().own_type(decl);
            if is_a(&mut j, &ClassRef::Project(t), "java.lang.Comparable") != Some(true) {
                continue;
            }
            let Some(chain) = superclasses(&mut j, t) else { continue };
            let mut defined = false;
            for s in &chain {
                match s.class() {
                    Some(ClassRef::Project(p)) => {
                        let (ps, pd) = j.cx().decl(*p);
                        defined |= pd.flags & flag::GENERATED_MEMBERS != 0
                            || declared(ps, p.decl, "equals", 1).is_some();
                    }
                    Some(c) if j.is(c, "java.lang.Object") => {}
                    _ => defined = true,
                }
            }
            if defined {
                continue;
            }
            let class_name = summary.nested_name(decl);
            let _ = ty;
            j.cx()
                .report(compare.anchor, format!("`{class_name}` orders its objects with `compareTo`, but keeps the identity `equals` of `Object`"))
                .note("sorted collections then treat objects as equal that hashed collections keep apart")
                .emit();
        }
    }
}
