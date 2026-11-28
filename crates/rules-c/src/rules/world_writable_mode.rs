use tx0_c::kind::{INT_LITERAL, LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `chmod(path, 0777)` or `umask(0)`: every user of the machine may then change the file,
/// or every file the program creates. `chmod` is not limited by the umask, and `umask(0)`
/// removes the limit for what follows.
///
/// The mode must be an integer literal with the bit for writing by others set.
pub(crate) struct WorldWritableMode(RuleInfo);

impl WorldWritableMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "world-writable-mode",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "a file is given permissions that let every user write to it",
        ))
    }
}

impl Default for WorldWritableMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WorldWritableMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["chmod", "fchmod", "fchmodat", "umask"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"chmod", b"fchmod", b"fchmodat", b"umask"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let index = match call.name() {
                b"umask" => 0,
                b"fchmodat" => 2,
                _ => 1,
            };
            let Some(mode) = args.get(index).map(|m| unparen(*m)) else { continue };
            if mode.kind() != LITERAL || mode.first_token().is_none_or(|t| t.kind() != INT_LITERAL) {
                continue;
            }
            let Some(value) = constant(mode) else { continue };
            let open = if call.name() == b"umask" { value == 0 } else { value & 0o002 != 0 };
            if !open || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(mode, format!("`{name}` lets every user write to the file"))
                .note("leave out the write permission for others")
                .emit();
        }
    }
}
