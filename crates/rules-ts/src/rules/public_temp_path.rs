use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, callee_name, string_constant};

/// Every user of the machine can create files in `/tmp`. A program that writes to a fixed
/// name there can be tricked by another user who created the file or a link of that name
/// first, into overwriting other files or reading planted data. `fs.mkdtemp` creates a
/// private directory with an unpredictable name.
///
/// Reported are string literals that start with `/tmp/`, `/var/tmp/` or `/dev/shm/` given
/// as the first argument of `fs` functions that create, open or write files.
pub(crate) struct PublicTempPath(RuleInfo);

impl PublicTempPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-temp-path",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a file is created at a fixed path in a shared temporary directory such as `/tmp`",
        ))
    }
}

impl Default for PublicTempPath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PublicTempPath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("/tmp/") && !cx.text().contains("/dev/shm/") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = callee_name(call) else { continue };
            if !matches!(
                name,
                "writeFile"
                    | "writeFileSync"
                    | "appendFile"
                    | "appendFileSync"
                    | "open"
                    | "openSync"
                    | "createWriteStream"
                    | "mkdir"
                    | "mkdirSync"
                    | "copyFile"
                    | "copyFileSync"
            ) {
                continue;
            }
            let Some(path) = arguments(call).first().and_then(|a| string_constant(*a)) else { continue };
            if ["/tmp/", "/var/tmp/", "/dev/shm/"].iter().any(|p| path.starts_with(p)) {
                cx.report(call, format!("`{path}` is a fixed name in a directory that every user can write"))
                    .emit();
            }
        }
    }
}
