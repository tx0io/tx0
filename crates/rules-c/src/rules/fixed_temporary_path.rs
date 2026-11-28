use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `fopen("/tmp/app.log", "w")`: anyone can create a file or a symbolic link of that
/// name in the shared directory before the program does, and the program then writes
/// where the other user chose. `mkstemp` makes a name no one can predict.
pub(crate) struct FixedTemporaryPath(RuleInfo);

impl FixedTemporaryPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "fixed-temporary-path",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-377"],
            "a file under `/tmp` is opened by a fixed name, which another user can create first",
        ))
    }
}

impl Default for FixedTemporaryPath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FixedTemporaryPath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !cx.text().contains("/tmp/") {
            return;
        }
        for call in Calls::named(cx, &[b"fopen", b"open", b"creat", b"freopen"]) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(path) = args.first().and_then(|a| literal_string(*a)) else { continue };
            if !(path.starts_with(b"/tmp/") || path.starts_with(b"/var/tmp/")) {
                continue;
            }
            let shown = String::from_utf8_lossy(&path).into_owned();
            cx.report(args[0], format!("`{shown}` is a fixed name in a directory every user can write to"))
                .emit();
        }
    }
}
