use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::STRING_LIT;
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};
use crate::syntax::{string_value, unparen};

use super::info;

/// Another user can create `/tmp/app.lock` or a symbolic link of that name before the program
/// does, and so read its data or make it overwrite a file of their choice. The `tempfile`
/// module creates files with unpredictable names and safe permissions.
pub(crate) struct PublicTempPath(RuleInfo);

impl PublicTempPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-temp-path",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-377"],
            "a file is opened at a fixed path in a directory that every user can write, such as `/tmp`",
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
        if !cx.text().contains("/tmp/")
            && !cx.text().contains("/var/tmp/")
            && !cx.text().contains("/dev/shm/")
        {
            return;
        }
        let names = ["open", "os.open", "io.open", "pathlib.Path", "os.mkdir", "os.makedirs", "codecs.open"];
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &names) {
            let Some(path) = Args::of(call).and_then(|a| a.positional.first().copied()).map(unparen) else {
                continue;
            };
            if path.kind() != STRING_LIT {
                continue;
            }
            let Some(value) = string_value(path) else { continue };
            let public =
                [b"/tmp/".as_slice(), b"/var/tmp/", b"/dev/shm/"].iter().any(|p| value.value.starts_with(p));
            if public {
                cx.report(
                    path,
                    "a fixed name in a shared temporary directory can be taken over by another user",
                )
                .emit();
            }
        }
    }
}
