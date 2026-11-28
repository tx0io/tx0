use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::ARG_LIST;

use super::support::{calls_named, news_of, string_value};

/// `new File("/tmp/report.txt")` uses a name that every user of the machine can predict
/// in a directory every user can write to. Another user can create the file first, or put
/// a link there, and so read or replace what the program writes (CWE-377).
/// `Files.createTempFile` picks an unpredictable name with safe permissions.
///
/// Reported is a string literal path in `/tmp`, `/var/tmp` or `/dev/shm` given to the
/// constructor of a `File`, a file stream, reader or writer, or to `Paths.get` or
/// `Path.of`.
pub(crate) struct PublicTempPath(RuleInfo);

impl PublicTempPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-temp-path",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-377"],
            "a file is created at a fixed path in a directory that every user can write to",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR, tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let public = |text: &str| ["/tmp/", "/var/tmp/", "/dev/shm/"].iter().any(|d| text.starts_with(d));
        let classes = [
            "File",
            "FileOutputStream",
            "FileInputStream",
            "FileWriter",
            "FileReader",
            "RandomAccessFile",
            "PrintWriter",
        ];
        for new in news_of(cx, &classes) {
            let Some(arg) = new.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child) else {
                continue;
            };
            if string_value(arg).is_some_and(|t| public(&t)) {
                found.push((arg, "a fixed name in a directory that every user can write to"));
            }
        }
        for (_, call) in calls_named(cx, &["get", "of"]) {
            let on_path = call.receiver.is_some_and(|r| r.text() == b"Paths" || r.text() == b"Path");
            let Some(arg) = call.arguments().next() else { continue };
            if on_path && string_value(arg).is_some_and(|t| public(&t)) {
                found.push((arg, "a fixed name in a directory that every user can write to"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
