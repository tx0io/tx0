use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use tx0_c_rules::paths::{Event, Resource};

/// `f = fopen(path, "r"); ... if (bad) return -1;`: on some path the function returns while
/// a stream it opened with `fopen`, `fdopen` or `tmpfile`, a pipe from `popen` or a
/// directory from `opendir` is still open and held only by a local variable. The
/// descriptor stays in use until the process ends, and data written to the stream may
/// never reach the file.
///
/// ```cpp
/// FILE *f = fopen(path, "w");
/// if (f == NULL)
///     return -1;
/// if (fputs(text, f) < 0)
///     return -1;      // f stays open
/// return fclose(f);
/// ```
///
/// The rule follows each function on its paths as `leak-on-early-return` does; a stream
/// is given away when it is stored, returned or passed to a function other than those of
/// the C library that only read or write it.
pub(crate) struct StreamNotClosed(RuleInfo);

impl StreamNotClosed {
    pub(crate) fn new() -> Self {
        Self(info(
            "stream-not-closed",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-775"],
            "a function returns while a stream or directory it opened is still open",
        ))
    }
}

impl Default for StreamNotClosed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StreamNotClosed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let scopes = crate::scope::Scopes::of(cx);
        for event in &flow.events(cx).0 {
            let Event::Leak { span, name, allocated, resource, at_end } = event else { continue };
            let what = match resource {
                Resource::Memory | Resource::Returned => continue,
                Resource::Directory => "closing the directory",
                Resource::Pipe => "closing the pipe",
                Resource::File => "closing the stream",
            };
            if flow.in_main(*span) || flow.uncertain(cx, &scopes, *span) {
                continue;
            }
            let message = if *at_end {
                format!("the function ends without {what} `{name}`")
            } else {
                format!("this returns without {what} `{name}`")
            };
            flow.emit(
                cx,
                *span,
                message,
                allocated.map(|a| (a, "opened here")),
                "the descriptor stays in use until the process ends",
            );
        }
    }
}
