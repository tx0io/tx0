use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::MEMBER_ACCESS;
use tx0_rule::{Context, Rule};

use crate::syntax::{BODIES, Call, operation};

use super::info;

/// `UnixFileMode.OtherWrite` lets any account on the machine change the file, and so the
/// configuration or code it holds. Permissions for the owner and, where needed, the group are
/// enough for almost every file a program creates. The rule reports the flag where it is
/// granted: in `SetUnixFileMode`, `Directory.CreateDirectory` and `UnixCreateMode`.
pub(crate) struct WorldWritableFileMode(RuleInfo);

impl WorldWritableFileMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "world-writable-file-mode",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "a file is given permissions that let every user write to it",
        ))
    }
}

impl Default for WorldWritableFileMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WorldWritableFileMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["OtherWrite"]) {
            return;
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            if !access.text().ends_with(b"UnixFileMode.OtherWrite") {
                continue;
            }
            let granted = access.ancestors().take_while(|a| !BODIES.contains(&a.kind())).any(|a| {
                Call::of(a).is_some_and(|c| c.named("SetUnixFileMode") || c.named("CreateDirectory"))
                    || operation(a)
                        .is_some_and(|o| o.operator == "=" && o.left.text().ends_with(b"UnixCreateMode"))
            });
            if granted {
                cx.report(access, "every user may write to this file").emit();
            }
        }
    }
}
