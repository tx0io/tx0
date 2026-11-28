use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, report_input};
use crate::syntax::calls;

/// `readfile('uploads/' . $_GET['file'])`: a file path or URL taken from the request lets
/// the sender read or change other files with `../`, or make the server fetch addresses
/// of their choice. The file functions and `curl_init` are checked; `basename` around the
/// value, or a fixed list of allowed files, prevents it.
pub(crate) struct PathFromRequest(RuleInfo);

impl PathFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "path-from-request",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-22"],
            "a file path or URL is taken from request input",
        ))
    }
}

const FILES: [&str; 17] = [
    "file_get_contents",
    "file_put_contents",
    "fopen",
    "readfile",
    "file",
    "unlink",
    "copy",
    "rename",
    "rmdir",
    "mkdir",
    "opendir",
    "scandir",
    "parse_ini_file",
    "highlight_file",
    "show_source",
    "simplexml_load_file",
    "curl_init",
];

impl Rule for PathFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let sinks: Vec<_> = calls(cx)
            .filter(|c| FILES.contains(&c.name()))
            .filter_map(|c| Some((c.node, c.arg(0)?)))
            .collect();
        for (call, arg) in sinks {
            report_input(
                cx,
                call,
                arg,
                "the file path or URL",
                "reduce it with `basename` or check it against allowed values",
            );
        }
    }
}
