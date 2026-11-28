use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, unparen};

/// `os.RemoveAll(os.TempDir())`: the directory for temporary files is shared by every
/// program of the user, and `RemoveAll` deletes all of it, along with the files other
/// programs are using. The same holds for the home directory and `/`. A directory made
/// for the program, with `os.MkdirTemp`, is what can be removed.
///
/// Reported is a call of `os.RemoveAll` whose argument is `os.TempDir()`,
/// `os.Getenv("HOME")`, `os.Getenv("TMPDIR")` or the constant `/`.
pub(crate) struct RemovesSystemDirectory(RuleInfo);

impl RemovesSystemDirectory {
    pub(crate) fn new() -> Self {
        Self(info(
            "removes-system-directory",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a shared system directory, such as the one for temporary files, is removed with everything in it",
        ))
    }
}

impl Default for RemovesSystemDirectory {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemovesSystemDirectory {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"os") || !cx.text().contains("RemoveAll(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"os", b"RemoveAll")) {
                continue;
            }
            let [dir] = arguments(call)[..] else { continue };
            let dir = unparen(dir);
            let shared = match called(&scopes, dir) {
                Some((b"os", b"TempDir")) => true,
                Some((b"os", b"Getenv")) => arguments(dir)
                    .first()
                    .and_then(|v| scopes.constant_string(*v))
                    .is_some_and(|v| v == b"HOME" || v == b"TMPDIR"),
                _ => scopes.constant_string(dir).is_some_and(|v| v == b"/"),
            };
            if shared {
                cx.report(
                    call,
                    format!(
                        "`{}` is shared; removing it deletes the files of other programs",
                        cx.text_of(dir)
                    ),
                )
                .note("remove a directory made for the program, as with `os.MkdirTemp`")
                .emit();
            }
        }
    }
}
