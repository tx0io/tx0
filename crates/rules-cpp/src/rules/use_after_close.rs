use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use tx0_c_rules::paths::{Event, Resource};

/// `fclose(f);` and then `fprintf(f, ...)` or `fgets(buf, n, f)` on some path: the stream
/// no longer exists, and using it is undefined. The same holds for a directory after
/// `closedir` and a pipe after `pclose`.
///
/// ```cpp
/// fclose(log);
/// if (verbose)
///     fprintf(log, "done\n");   // log was closed above
/// ```
///
/// The rule follows each function on its paths as `use-after-free` does. A use is a call
/// of a function of the C library that reads or writes the stream, such as `fprintf`,
/// `fputs`, `fread`, `fflush` or `readdir`.
pub(crate) struct UseAfterClose(RuleInfo);

impl UseAfterClose {
    pub(crate) fn new() -> Self {
        Self(info(
            "use-after-close",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-672"],
            "a stream or directory is used after it was closed",
        ))
    }
}

impl Default for UseAfterClose {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UseAfterClose {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        for event in &flow.events(cx).0 {
            if let Event::UseReleased { span, name, released, resource } = event
                && *resource != Resource::Memory
            {
                flow.emit(
                    cx,
                    *span,
                    format!("`{name}` is used after it was closed"),
                    released.map(|r| (r, "closed here")),
                    "a closed stream must not be used again",
                );
            }
        }
    }
}
