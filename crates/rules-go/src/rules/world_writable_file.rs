use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, int_value};

/// `os.Chmod(path, 0o777)`: with the write bit for others set, any account on the machine
/// can change the file, or add and replace files in the directory. Unlike the modes given
/// when a file is created, which the process's umask reduces, a mode set by `Chmod` applies
/// as it is. Files usually need `0o644` or `0o600`, directories `0o755` or `0o700`.
///
/// The mode must be an integer literal with the bit `0o002` set, passed to `os.Chmod`,
/// resolved through the imports. Modes such as `0o666` given to `os.WriteFile` or
/// `os.MkdirAll` are left alone, since the umask is meant to decide there.
pub(crate) struct WorldWritableFile(RuleInfo);

impl WorldWritableFile {
    pub(crate) fn new() -> Self {
        Self(info(
            "world-writable-file",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "the mode of a file is changed to one that lets every user write to it",
        ))
    }
}

impl Default for WorldWritableFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WorldWritableFile {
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
            let Some((b"os", function)) = called(&scopes, call) else { continue };
            if function != b"Chmod" {
                continue;
            }
            let at = 1;
            let Some(mode) = arguments(call).get(at).copied() else { continue };
            let Some(bits) = int_value(mode).filter(|m| m & 0o002 != 0) else { continue };
            let function = String::from_utf8_lossy(function);
            cx.report(mode, format!("`os.{function}` with mode {bits:#o} lets every user write"))
                .note("leave out the write bit for others, as in 0o644 for files and 0o755 for directories")
                .emit();
        }
    }
}
