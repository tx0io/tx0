use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::JType;
use tx0_project::java::written::Prim;

use crate::summary::uses;
use crate::typed::type_arg;
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `ids.remove(id)` with a `List<Short>` and a `short id` does not remove the value: Java
/// prefers widening the `short` to an `int` over boxing it, so it calls `remove(int index)` and
/// removes whatever is at that position, or throws when the index is out of range. The same
/// holds for `byte` with `List<Byte>` and `char` with `List<Character>`.
///
/// The list and the argument are typed across files, and the call must resolve to the
/// `remove(int)` of the list.
pub(crate) struct RemoveTakesIndex(RuleInfo);

impl RemoveTakesIndex {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "remove-by-index-on-small-number-list",
                Tier::Default,
                Level::Error,
                &["bug"],
                "`remove` of a `short`, `byte` or `char` on a list of their boxes removes by index",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for RemoveTakesIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemoveTakesIndex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for RemoveTakesIndex {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for u in summary.uses.iter().filter(|u| u.kind == uses::LOOKUP && summary.str(u.name) == "remove") {
            let [recv, arg] = summary.use_args(u) else { continue };
            let JType::Prim(p) = j.expr(*arg) else { continue };
            let boxed = match p {
                Prim::Short => "java.lang.Short",
                Prim::Byte => "java.lang.Byte",
                Prim::Char => "java.lang.Character",
                _ => continue,
            };
            let receiver = j.expr(*recv);
            let Some(element) = type_arg(&mut j, &receiver, "java.util.List", 0) else { continue };
            if !element.class().is_some_and(|c| j.is(c, boxed)) {
                continue;
            }
            let Some(method) = j.call(&receiver, "remove", &[JType::Prim(p)]) else { continue };
            if method.params.first() != Some(&JType::Prim(Prim::Int)) {
                continue;
            }
            let simple = boxed.rsplit('.').next().unwrap_or(boxed);
            j.cx().report(u.anchor, format!("this `{}` widens to an index, so `remove` drops a position of the `List<{simple}>`, not the value", p.name()))
                .note(format!("box the value, as `{simple}.valueOf(...)`, to remove it by value"))
                .emit();
        }
    }
}
