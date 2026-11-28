use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ANONYMOUS_METHOD, LAMBDA_EXPR, LOCK_STMT, NAME_REF};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, calls_named};
use crate::types::type_of;

use super::info;

/// The iterations of a parallel loop run on several threads at once. `List<T>`,
/// `Dictionary<TKey, TValue>` and `HashSet<T>` allow only one writer at a time; concurrent
/// `Add` calls lose elements or corrupt the collection. A concurrent collection, a lock, or
/// collecting per iteration and merging afterwards avoids it.
pub(crate) struct ParallelLoopSharedCollection(RuleInfo);

impl ParallelLoopSharedCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "parallel-loop-shared-collection",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the body of `Parallel.For` or `Parallel.ForEach` adds to a `List`, `Dictionary` or `HashSet` declared outside it, which is not thread-safe",
        ))
    }
}

impl Default for ParallelLoopSharedCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParallelLoopSharedCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["For", "ForEach"]) {
            if !call.receiver_is(&["Parallel", "System.Threading.Tasks.Parallel"]) {
                continue;
            }
            let Some(lambda) =
                call.arguments().find(|a| a.kind() == LAMBDA_EXPR || a.kind() == ANONYMOUS_METHOD)
            else {
                continue;
            };
            for inner in lambda.descendants().filter_map(Call::of) {
                if !["Add", "Remove", "Insert", "AddRange", "Clear"].iter().any(|n| inner.named(n)) {
                    continue;
                }
                let Some(receiver) = inner.receiver.filter(|r| r.kind() == NAME_REF) else { continue };
                let Some(ty) = type_of(receiver) else { continue };
                if !["List<", "Dictionary<", "HashSet<", "SortedList<", "Queue<", "Stack<"]
                    .iter()
                    .any(|p| ty.starts_with(p))
                {
                    continue;
                }
                if inner.node.ancestors().take_while(|a| a.id() != lambda.id()).any(|a| a.kind() == LOCK_STMT)
                {
                    continue;
                }
                let shown = String::from_utf8_lossy(receiver.text()).into_owned();
                cx.report(inner.node, format!("`{shown}` is a `{ty}` changed from several threads at once"))
                    .emit();
            }
        }
    }
}
