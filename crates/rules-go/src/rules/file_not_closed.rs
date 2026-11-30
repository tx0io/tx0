use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::resource::{Names, acquisitions, uses};
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `f, err := os.Open(path)` in a function that never calls `f.Close()`: the descriptor
/// stays open until the garbage collector happens to run the file's finalizer, so a
/// program that opens files in a loop can run out of descriptors, and data written to a
/// file may not reach the disk before the program ends.
///
/// The call must be `Open`, `Create`, `OpenFile` or `CreateTemp` of `os`, resolved through
/// the imports, and its first result must go to a local variable. The function must not
/// call `Close` on the variable, and the variable must not leave the function: a file that
/// is returned, stored or passed to another function may be closed elsewhere.
pub(crate) struct FileNotClosed(RuleInfo);

impl FileNotClosed {
    pub(crate) fn new() -> Self {
        Self(info(
            "file-not-closed",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources"],
            "a file is opened and never closed",
        ))
    }
}

impl Default for FileNotClosed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FileNotClosed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.imports(&["os"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"os") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut names = Names::default();
        for acquired in acquisitions(cx, &scopes) {
            let Some((b"os", function @ (b"Open" | b"Create" | b"OpenFile" | b"CreateTemp"))) =
                called(&scopes, acquired.call)
            else {
                continue;
            };
            let uses = uses(&scopes, &mut names, acquired.function, acquired.target);
            if uses.escapes || uses.methods.contains(&&b"Close"[..]) {
                continue;
            }
            let name = String::from_utf8_lossy(acquired.name.text()).into_owned();
            let function = String::from_utf8_lossy(function);
            cx.report(acquired.call, format!("the file `{name}` from `os.{function}` is never closed"))
                .note(format!(
                    "close it when done, usually with `defer {name}.Close()` after the error check"
                ))
                .emit();
        }
    }
}
