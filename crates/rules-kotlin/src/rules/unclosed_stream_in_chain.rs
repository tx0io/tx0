use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `FileInputStream(path).readBytes()` and `file.bufferedReader().readLine()` open a stream
/// and read from it in one expression, and nothing holds the stream to close it: the file
/// handle stays open until the garbage collector finalizes it, if ever. In a server or a
/// loop the process runs out of file handles; on Windows the file cannot be deleted or
/// renamed meanwhile. `FileWriter(file).write(text)` is worse: the text sits in the
/// writer's buffer and may never reach the file. `use { }`, or `File.readBytes()`,
/// `readText()` and `writeText()`, which close for themselves, avoid that.
///
/// Reported for `readBytes`, `readText`, `readLine`, `read`, `lines`, `copyTo`, `write`,
/// `append`, `print` and `println` called directly on a stream or reader opened in the
/// same expression: by a constructor such as `FileInputStream`, `FileReader`,
/// `FileWriter` or `PrintWriter`, by `openStream()`, or by `inputStream()`, `reader()`,
/// `bufferedReader()`, `outputStream()`, `writer()` or `bufferedWriter()` on a file.
pub(crate) struct UnclosedStreamInChain(RuleInfo);

impl UnclosedStreamInChain {
    pub(crate) fn new() -> Self {
        Self(info(
            "unclosed-stream-in-chain",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources", "cwe-775"],
            "a stream or reader is opened and used in one expression, so nothing ever closes it",
        ))
    }
}

impl Default for UnclosedStreamInChain {
    fn default() -> Self {
        Self::new()
    }
}

const TERMINALS: &[&str] =
    &["readBytes", "readText", "readLine", "read", "lines", "copyTo", "write", "append", "print", "println"];
const CONSTRUCTORS: &[&str] = &[
    "FileInputStream",
    "FileOutputStream",
    "FileReader",
    "FileWriter",
    "RandomAccessFile",
    "PrintWriter",
    "PrintStream",
];
const WRAPPERS: &[&str] = &[
    "BufferedReader",
    "BufferedWriter",
    "InputStreamReader",
    "OutputStreamWriter",
    "BufferedInputStream",
    "BufferedOutputStream",
    "DataInputStream",
    "DataOutputStream",
];
const OPENERS: &[&str] =
    &["inputStream", "reader", "bufferedReader", "outputStream", "writer", "bufferedWriter"];

impl Rule for UnclosedStreamInChain {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in calls_named(cx, TERMINALS) {
            let Some(receiver) = call.receiver() else { continue };
            if call.callee.kind() != DOT_EXPR {
                continue;
            }
            let Some(opened) = opened_stream(&scopes, unparen(receiver)) else { continue };
            let name = call.name().unwrap_or("read");
            cx.report(call.node, format!("the stream opened by `{opened}` is never closed after `{name}`"))
                .note("wrap it in `use { }`, or call the function on the file, which closes by itself")
                .emit();
        }
    }
}

/// What opens a stream in an expression, if it does: a constructor, `openStream()`, or an
/// opener called on a file.
fn opened_stream(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<String> {
    let call = Call::of(expr)?;
    let name = call.name()?;
    if call.callee.kind() == NAME_REF && CONSTRUCTORS.contains(&name) && call.arg_count() >= 1 {
        // `PrintWriter(writer)` and the like wrap a stream someone else owns.
        if matches!(name, "PrintWriter" | "PrintStream")
            && !call.args().first().is_some_and(|a| file_like(scopes, *a))
        {
            return None;
        }
        return Some(name.to_owned());
    }
    // Wrappers around a stream just opened, as `FileReader(f).buffered()` or
    // `BufferedReader(FileReader(f))`, leave it as unclosed as before.
    if WRAPPERS.contains(&name) && call.callee.kind() == NAME_REF {
        return opened_stream(scopes, unparen(*call.args().first()?));
    }
    if matches!(name, "buffered" | "bufferedReader" | "reader" | "writer" | "bufferedWriter")
        && let Some(inner) = call.receiver().and_then(|r| opened_stream(scopes, unparen(r)))
    {
        return Some(inner);
    }
    if name == "openStream" && call.arg_count() == 0 && call.receiver().is_some() {
        return Some("openStream()".to_owned());
    }
    if OPENERS.contains(&name) && call.arg_count() <= 1 && call.lambdas().is_empty() {
        let receiver = call.receiver()?;
        if file_like(scopes, receiver) {
            return Some(format!("{name}()"));
        }
    }
    None
}

/// Whether an expression is a file: `File(...)`, a string path given to a constructor, a
/// variable declared as a `File` or `Path`, or one named as a file.
fn file_like(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        CALL_EXPR => Call::of(expr).is_some_and(|c| c.callee.kind() == NAME_REF && c.name() == Some("File")),
        STRING_TEMPLATE => true,
        NAME_REF => {
            if let Some(known) = scopes.var_of(expr).and_then(|v| known_type(scopes, v)) {
                return matches!(known.name.as_str(), "File" | "Path");
            }
            let name = text(expr);
            name == "file" || name.ends_with("File")
        }
        _ => false,
    }
}
