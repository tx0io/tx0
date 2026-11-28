use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls, int_value};

/// `chmod($file, 0777)` and `umask(0)`: permissions that let every user of the machine
/// write a file let any other program or account change it, including code that the
/// application later runs.
pub(crate) struct WorldWritablePermission(RuleInfo);

impl WorldWritablePermission {
    pub(crate) fn new() -> Self {
        Self(info(
            "world-writable-permission",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "a file is made writable by every user",
        ))
    }
}

impl Rule for WorldWritablePermission {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for call in calls(cx) {
            match call.name() {
                "chmod" => {
                    if let Some(mode) = call.arg(1).and_then(int_value).filter(|m| m & 0o002 != 0) {
                        found.push((
                            call.node,
                            format!("`chmod` sets the mode {mode:o}, which every user can write"),
                        ));
                    }
                }
                "umask" if call.arg(0).and_then(int_value).is_some_and(|m| m & 0o002 == 0) => {
                    found
                        .push((call.node, "this `umask` lets new files be written by every user".to_owned()));
                }
                _ => {}
            }
        }
        for (node, message) in found {
            cx.report(node, message)
                .note("give write permission only to the owner, or the owner and group")
                .emit();
        }
    }
}
