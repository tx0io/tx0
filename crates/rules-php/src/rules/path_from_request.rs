use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{METHOD_CALL, NEW_EXPR};
use tx0_rule::{Context, Rule};

use super::{info, report_input};
use crate::syntax::{Call, call_args, calls, method_name, plain_name};

/// `readfile('uploads/' . $_GET['file'])`: a file path or URL taken from the request lets
/// the sender read or change other files with `../`, or make the server fetch addresses
/// of their choice. The file functions, `curl_init` and the file responses of Laravel,
/// `response()->download(...)` and `response()->file(...)`, and of Symfony,
/// `new BinaryFileResponse(...)` and `$this->file(...)` in a controller, are checked;
/// `basename` around the value, or a fixed list of allowed files, prevents it.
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
        let mut sinks: Vec<_> = calls(cx)
            .filter(|c| FILES.contains(&c.name()))
            .filter_map(|c| Some((c.node, c.arg(0)?)))
            .collect();
        for new in cx.nodes_of(NEW_EXPR) {
            let response = new
                .first_child()
                .and_then(plain_name)
                .is_some_and(|n| n == "binaryfileresponse" || n.ends_with("\\binaryfileresponse"));
            if response {
                sinks.extend(call_args(new).next().map(|a| (new, a)));
            }
        }
        if cx.text_has("Symfony\\") {
            for call in cx.nodes_of(METHOD_CALL) {
                let file = method_name(call).is_some_and(|m| m == "file")
                    && call.first_child().is_some_and(|r| r.text() == b"$this");
                if file {
                    sinks.extend(call_args(call).next().map(|a| (call, a)));
                }
            }
        }
        if cx.text_has("response()") {
            for call in cx.nodes_of(METHOD_CALL) {
                let sends = method_name(call).is_some_and(|m| m == "download" || m == "file");
                let response = call
                    .first_child()
                    .and_then(Call::of)
                    .is_some_and(|c| c.name() == "response" && c.arg_count() == 0);
                if sends && response {
                    sinks.extend(call_args(call).next().map(|a| (call, a)));
                }
            }
        }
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
