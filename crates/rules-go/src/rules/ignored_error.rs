use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::EXPR_STMT;
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{called, method_call, statement_call, unparen};

/// `os.MkdirAll(dir, 0o755)` or `json.Unmarshal(data, &v)` as a statement: the call reports
/// failure only through its error, which nothing reads, so the code goes on as if the
/// directory existed or `v` held the data.
///
/// The function must be one of a list of functions of `os` that change the file system or
/// the environment, `Unmarshal` of `encoding/json` or `encoding/xml`, or `Decode` and
/// `Encode` called on the result of `NewDecoder` or `NewEncoder` of `encoding/json`,
/// `encoding/xml` or `encoding/gob`, all resolved through the imports. Only expression
/// statements are reported: `_ = os.Chmod(path, mode)` says that the error is dropped on
/// purpose, and a deferred call is usually cleanup whose failure does not matter. For the
/// same reason `os.Remove` and `os.RemoveAll` are not on the list.
pub(crate) struct IgnoredError(RuleInfo);

impl IgnoredError {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-error",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the error of a standard library call that changes files, the environment or a value is dropped",
        ))
    }
}

impl Default for IgnoredError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = statement_call(stmt) else { continue };
            let Some(function) = returning_error(&scopes, call) else { continue };
            cx.report(call, format!("the error of `{function}` is dropped"))
                .note("check it, or assign it to `_` to show that it is dropped on purpose")
                .emit();
        }
    }
}

/// Functions of `os` that change the file system or the environment and return only an
/// error.
const OS: [&str; 14] = [
    "Chdir",
    "Chmod",
    "Chown",
    "Chtimes",
    "Lchown",
    "Link",
    "Mkdir",
    "MkdirAll",
    "Rename",
    "Setenv",
    "Symlink",
    "Truncate",
    "Unsetenv",
    "WriteFile",
];

/// The name of the function, if the call is one whose error matters.
fn returning_error(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> Option<String> {
    let name = |p: &[u8], f: &[u8]| {
        let p = p.rsplit(|&b| b == b'/').next().unwrap_or(p);
        format!("{}.{}", String::from_utf8_lossy(p), String::from_utf8_lossy(f))
    };
    if let Some((package, function)) = called(scopes, call) {
        let matches = match package {
            b"os" => OS.iter().any(|f| f.as_bytes() == function),
            b"encoding/json" | b"encoding/xml" => function == b"Unmarshal",
            _ => false,
        };
        return matches.then(|| name(package, function));
    }
    let (receiver, method @ (b"Decode" | b"Encode")) = method_call(call)? else { return None };
    let (package, constructor) = called(scopes, unparen(receiver))?;
    let codec = matches!(package, b"encoding/json" | b"encoding/xml" | b"encoding/gob");
    let paired = matches!((method, constructor), (b"Decode", b"NewDecoder") | (b"Encode", b"NewEncoder"));
    (codec && paired)
        .then(|| format!("{}(...).{}", name(package, constructor), String::from_utf8_lossy(method)))
}
