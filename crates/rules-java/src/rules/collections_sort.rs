use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_rule::replace;

use super::support::calls_named;
use crate::syntax::unparen;

/// Since Java 8, `list.sort(comparator)` sorts a list in place, and `Collections.sort` only
/// calls it. Calling the list's own method is shorter and lets a list type sort in its own
/// way.
///
/// The fix writes `list.sort(...)`, with `null` for the natural order.
///
/// Not reported where the build file names a Java before 8.
pub(crate) struct CollectionsSort(RuleInfo);

impl CollectionsSort {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-list-sort",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a list is sorted with `Collections.sort`, where `List.sort` is the method of the list itself",
        ))
    }
}

impl Default for CollectionsSort {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CollectionsSort {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 8) {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["sort"]) {
            if call.receiver.is_none_or(|r| r.text() != b"Collections") {
                continue;
            }
            let args: Vec<_> = call.arguments().collect();
            let simple = |n: tx0_syntax::SyntaxNode<'_>| {
                let n = unparen(n);
                [tx0_java::kind::NAME_REF, tx0_java::kind::FIELD_ACCESS, tx0_java::kind::METHOD_CALL]
                    .contains(&n.kind())
            };
            match args.as_slice() {
                [list] if simple(*list) => found.push((node, *list, None)),
                [list, order] if simple(*list) => found.push((node, *list, Some(*order))),
                _ => {}
            }
        }
        for (node, list, order) in found {
            let order = order.map_or("null".to_owned(), |o| cx.text_of(o).to_owned());
            let text = format!("{}.sort({order})", cx.text_of(list));
            cx.report(node, "`List.sort` sorts the list directly")
                .fix(Applicability::Safe, "call sort on the list", vec![replace(node, text)])
                .emit();
        }
    }
}
