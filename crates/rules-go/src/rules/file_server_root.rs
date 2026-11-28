use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `http.FileServer(http.Dir("/"))`: the server hands out every file the process may read,
/// such as keys and configuration, and with `"."` the source and configuration of the
/// program itself. A directory that holds only the files meant for clients keeps the rest
/// out of reach.
///
/// Reported is `http.Dir` with the constant `/`, `.` or `./`, given to `http.FileServer`
/// or used on its own.
pub(crate) struct FileServerRoot(RuleInfo);

impl FileServerRoot {
    pub(crate) fn new() -> Self {
        Self(info(
            "file-server-root",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-552"],
            "files are served from the root or the working directory",
        ))
    }
}

impl Default for FileServerRoot {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FileServerRoot {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") || !cx.text().contains("Dir(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"net/http", b"Dir")) {
                continue;
            }
            let [dir] = arguments(call)[..] else { continue };
            let Some(path) = scopes.constant_string(dir) else { continue };
            let shown = match path.as_slice() {
                b"/" => "the root of the file system",
                b"." | b"./" => "the working directory",
                _ => continue,
            };
            cx.report(call, format!("files are served from {shown}"))
                .note("serve a directory that holds only the files meant for clients")
                .emit();
        }
    }
}
