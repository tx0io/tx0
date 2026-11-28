use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::request::{Arg, Framework, context_sinks, sinks};

/// `os.ReadFile(filepath.Join(root, r.URL.Query().Get("name")))`: a name from the request
/// can contain `../`, or be an absolute path, and so reach any file the process may read
/// or write, not only those under `root`. Joining and cleaning do not stop that;
/// `filepath.Base`, `filepath.IsLocal`, or `os.Root` (Go 1.24) keep the name inside.
///
/// A request value is a query or form value, a header, the path or the referrer of an
/// `*http.Request` parameter, or a local variable built from one, as described for the
/// request values of the pack. It must reach the path of `os.Open`, `os.OpenFile`,
/// `os.Create`, `os.ReadFile`, `os.WriteFile`, `os.Remove`, `os.RemoveAll`, `os.Mkdir`,
/// `os.MkdirAll`, `os.ReadDir`, `os.Stat`, `ioutil.ReadFile`, `ioutil.WriteFile` or the
/// file argument of `http.ServeFile`. A variable that the function checks in a condition
/// is taken as validated. The methods of the handler contexts of gin, echo and fiber that
/// send a file, such as `c.File`, `c.Attachment` or `c.SendFile`, are paths too.
pub(crate) struct RequestPathInFileAccess(RuleInfo);

impl RequestPathInFileAccess {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-path-in-file-access",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-22"],
            "a file is opened, written or removed at a path taken from an HTTP request without a check",
        ))
    }
}

impl Default for RequestPathInFileAccess {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: [(&[u8], &[u8], Arg); 15] = [
    (b"os", b"Open", Arg::At(0)),
    (b"os", b"OpenFile", Arg::At(0)),
    (b"os", b"Create", Arg::At(0)),
    (b"os", b"ReadFile", Arg::At(0)),
    (b"os", b"WriteFile", Arg::At(0)),
    (b"os", b"Remove", Arg::At(0)),
    (b"os", b"RemoveAll", Arg::At(0)),
    (b"os", b"Mkdir", Arg::At(0)),
    (b"os", b"MkdirAll", Arg::At(0)),
    (b"os", b"ReadDir", Arg::At(0)),
    (b"os", b"Stat", Arg::At(0)),
    (b"io/ioutil", b"ReadFile", Arg::At(0)),
    (b"io/ioutil", b"WriteFile", Arg::At(0)),
    (b"net/http", b"ServeFile", Arg::At(2)),
    (b"os", b"Lstat", Arg::At(0)),
];

/// The methods of the handler contexts of frameworks that send or save a file.
const METHODS: [(Framework, &[u8], Arg); 8] = [
    (Framework::Gin, b"File", Arg::At(0)),
    (Framework::Gin, b"FileAttachment", Arg::At(0)),
    (Framework::Gin, b"SaveUploadedFile", Arg::At(1)),
    (Framework::Echo, b"File", Arg::At(0)),
    (Framework::Echo, b"Attachment", Arg::At(0)),
    (Framework::Echo, b"Inline", Arg::At(0)),
    (Framework::Fiber, b"SendFile", Arg::At(0)),
    (Framework::Fiber, b"Download", Arg::At(0)),
];

impl Rule for RequestPathInFileAccess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = sinks(cx, &FUNCTIONS);
        found.extend(context_sinks(cx, &METHODS));
        found.sort_by_key(|(arg, _)| arg.text_range().start);
        for (arg, function) in found {
            cx.report(arg, format!("`{function}` is given a path taken from the request"))
                .note("a name with `../` or a leading `/` reaches files outside the intended directory; keep it local with `filepath.IsLocal` or `os.Root`")
                .emit();
        }
    }
}
