use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{COMP_FOR, FOR_STMT};
use tx0_rule::{Context, Rule};

use crate::api::{Args, method_call};
use crate::syntax::unparen;

use super::info;

/// A file object yields its lines when iterated, one at a time; `readlines()` loads them all
/// into memory before the loop starts, which matters for large files and changes nothing
/// else.
pub(crate) struct ReadlinesInLoop(RuleInfo);

impl ReadlinesInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "readlines-in-loop",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a loop iterates `f.readlines()`, which reads the whole file into a list first, where iterating the file reads line by line",
        ))
    }
}

impl Default for ReadlinesInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReadlinesInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".readlines()") {
            return;
        }
        for stmt in cx.nodes_of(FOR_STMT).chain(cx.nodes_of(COMP_FOR)) {
            let Some(iterable) = stmt.children().nth(1).map(unparen) else { continue };
            if matches!(method_call(iterable), Some((_, b"readlines")))
                && Args::of(iterable).is_some_and(|a| a.positional.is_empty() && a.keywords.is_empty())
            {
                cx.report(iterable, "iterating the file reads one line at a time instead of all at once")
                    .emit();
            }
        }
    }
}
