use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `os.Create("/tmp/report.txt")`: every user can write to `/tmp`, so another account can
/// create the name first, as a file it controls or a link to a file of the program's user,
/// and the program then writes into it or truncates the target. `os.CreateTemp` and
/// `os.MkdirTemp` pick a fresh name and create it atomically.
///
/// The path must be a constant string of the file that starts with `/tmp/`, `/var/tmp/` or
/// `/dev/shm/`, passed to `Create`, `WriteFile`, `OpenFile` or `Mkdir` of `os`, resolved
/// through the imports.
pub(crate) struct FixedTempPath(RuleInfo);

impl FixedTempPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "fixed-temp-path",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-377"],
            "a file is created under a fixed name in a shared temporary directory",
        ))
    }
}

impl Default for FixedTempPath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FixedTempPath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["os"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"os") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"os", function @ (b"Create" | b"WriteFile" | b"OpenFile" | b"Mkdir"))) =
                called(&scopes, call)
            else {
                continue;
            };
            let Some(path) = arguments(call).first().copied() else { continue };
            let Some(text) = scopes.constant_string(path) else { continue };
            let shared = [&b"/tmp/"[..], b"/var/tmp/", b"/dev/shm/"]
                .iter()
                .any(|dir| text.starts_with(dir) && text.len() > dir.len());
            if !shared {
                continue;
            }
            let function = String::from_utf8_lossy(function);
            let text = String::from_utf8_lossy(&text);
            cx.report(
                path,
                format!(
                    "`os.{function}` uses the fixed path `{text}` in a directory every user can write to"
                ),
            )
            .note("use `os.CreateTemp` or `os.MkdirTemp`, which pick a fresh name")
            .emit();
        }
    }
}
