use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, CLASS_TYPE, METHOD_CALL, NAME_REF, NEW_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::static_call;
use super::info;
use crate::decl::{names_type, simple_name};
use crate::scope::{Scopes, Target};
use crate::syntax::{Call, unparen};
use crate::types::{STRING, type_of};

/// ```java
/// byte[] head = new FileInputStream(path).readNBytes(16);
/// long count = Files.lines(log).count();
/// props.load(new FileInputStream("app.properties"));
/// ```
///
/// Each line opens a file and uses it in the same expression, and nothing holds the
/// stream to close it. The handle stays open until the garbage collector gets to it, if
/// ever: a server or a loop runs out of file handles, and on Windows the file cannot be
/// deleted or renamed meanwhile. `new FileWriter(f).write(text)` is worse, as the text
/// may stay in the writer's buffer and never reach the file. A stream of `Files.lines`,
/// `Files.list`, `Files.walk` or `Files.find` holds an open file or directory too, and
/// its own documentation asks for `try`-with-resources.
///
/// Reported is a call on a stream, reader, writer, archive or socket opened in the same
/// expression, by `new` of a file stream, reader, writer, `RandomAccessFile`, `ZipFile`,
/// `JarFile` or `Socket`, by a buffering or decoding wrapper around one, by `Files`
/// factories or by `openStream()`; for the streams of `Files`, a chain of stream
/// operations ending in one that gives no stream. Also reported is a stream opened with
/// `new` as the argument of a method that reads or writes it and does not close it:
/// `load`, `loadFromXML`, `store` and `storeToXML` of `Properties` and `KeyStore`,
/// `fromJson` of `Gson`, `ImageIO.read`, `Files.copy` and the reading methods of
/// `IOUtils`, `ByteStreams` and `CharStreams`. Calls that hand the handle on, as
/// `getChannel()` or a socket's `getInputStream()`, are left alone: what they return
/// closes it. Test code, which opens throwaway files, is left alone.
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

/// Classes whose construction opens a file, archive or socket.
const OPENED: [&str; 9] = [
    "java.io.FileInputStream",
    "java.io.FileOutputStream",
    "java.io.FileReader",
    "java.io.FileWriter",
    "java.io.RandomAccessFile",
    "java.util.zip.ZipFile",
    "java.util.jar.JarFile",
    "java.net.Socket",
    "java.net.ServerSocket",
];

/// Classes that open a file when given a file name or a `File`, and wrap a stream
/// otherwise.
const OPENED_BY_NAME: [&str; 3] = ["java.io.PrintWriter", "java.io.PrintStream", "java.util.Formatter"];

/// Classes that wrap a stream, reader or writer and close it when they are closed.
const WRAPPERS: [&str; 16] = [
    "java.io.BufferedReader",
    "java.io.BufferedWriter",
    "java.io.BufferedInputStream",
    "java.io.BufferedOutputStream",
    "java.io.InputStreamReader",
    "java.io.OutputStreamWriter",
    "java.io.DataInputStream",
    "java.io.DataOutputStream",
    "java.io.ObjectInputStream",
    "java.io.ObjectOutputStream",
    "java.io.LineNumberReader",
    "java.util.zip.GZIPInputStream",
    "java.util.zip.GZIPOutputStream",
    "java.util.zip.ZipInputStream",
    "java.util.jar.JarInputStream",
    "java.util.Scanner",
];

/// Factories of `Files` that open a stream, reader or writer.
const FILES_IO: [&str; 4] = ["newInputStream", "newOutputStream", "newBufferedReader", "newBufferedWriter"];

/// Factories of `Files` that give a `Stream` holding an open file or directory.
const FILES_STREAMS: [&str; 4] = ["lines", "list", "walk", "find"];

/// Stream operations that give another stream, which closes the first when closed.
const INTERMEDIATE: [&str; 21] = [
    "filter",
    "map",
    "mapToInt",
    "mapToLong",
    "mapToDouble",
    "mapToObj",
    "flatMap",
    "mapMulti",
    "distinct",
    "sorted",
    "peek",
    "limit",
    "skip",
    "takeWhile",
    "dropWhile",
    "boxed",
    "parallel",
    "sequential",
    "unordered",
    "onClose",
    "asLongStream",
];

/// Methods that hand on what the resource holds: the returned object closes it.
const HANDING_ON: [&str; 7] =
    ["close", "getChannel", "getFD", "getInputStream", "getOutputStream", "iterator", "spliterator"];

impl Rule for UnclosedStreamInChain {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Test code opens throwaway files and databases; what it leaks dies with the test run.
        if cx.in_test_file() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for node in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(node) else { continue };
            if let Some(receiver) = call.receiver.map(unparen) {
                if HANDING_ON.iter().any(|m| call.named(m)) {
                    continue;
                }
                if opens(&scopes, receiver) {
                    found.push((receiver, node));
                    continue;
                }
                if is_files_stream(&scopes, receiver) && !INTERMEDIATE.iter().any(|m| call.named(m)) {
                    found.push((receiver, node));
                    continue;
                }
            }
            if consumes(&scopes, &call, node) {
                for arg in call.arguments().map(unparen) {
                    if arg.kind() == NEW_EXPR && opens(&scopes, arg) {
                        found.push((arg, node));
                    }
                }
            }
        }
        for (opened, call) in found {
            cx.report(opened, "this stream is opened and used in one expression, and nothing closes it")
                .label(call, "used here, then dropped")
                .note("open it in a `try`-with-resources statement, which closes it when the block ends")
                .emit();
        }
    }
}

/// Whether an expression opens a file, archive or socket: `new` of one of the classes, a
/// wrapper around such an expression, a factory of `Files` or `openStream()`.
fn opens(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == NEW_EXPR {
        let Some(ty) = expr.child(CLASS_TYPE) else { return false };
        // An anonymous subclass may override `close` or keep the object.
        if expr.child(tx0_java::kind::CLASS_BODY).is_some() {
            return false;
        }
        let first = expr.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child);
        if OPENED.iter().any(|q| names_type(scopes, ty, q)) {
            // A stream on a descriptor, such as `FileDescriptor.out`, opens nothing, and
            // closing it would close the descriptor for everyone.
            return !first.is_some_and(|a| on_descriptor(scopes, a));
        }
        if OPENED_BY_NAME.iter().any(|q| names_type(scopes, ty, q)) {
            return first.is_some_and(|a| names_file(scopes, a));
        }
        if names_type(scopes, ty, "java.util.Scanner") {
            // `new Scanner(String)` reads the string; a `File` or `Path` opens the file.
            return first.is_some_and(|a| is_file_object(scopes, a) || opens(scopes, a));
        }
        if WRAPPERS.iter().any(|q| names_type(scopes, ty, q)) {
            return first.is_some_and(|a| opens(scopes, a));
        }
        return false;
    }
    if static_call(scopes, expr, "java.nio.file.Files", &FILES_IO) {
        return true;
    }
    Call::of(expr).is_some_and(|c| c.named("openStream") && c.arg_count() == 0 && c.receiver.is_some())
}

/// Whether an expression is a stream of `Files` holding an open file or directory, or one
/// made from it by intermediate operations.
fn is_files_stream(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let mut expr = unparen(expr);
    for _ in 0..32 {
        if static_call(scopes, expr, "java.nio.file.Files", &FILES_STREAMS) {
            return true;
        }
        let Some(call) = Call::of(expr) else { return false };
        if !INTERMEDIATE.iter().any(|m| call.named(m)) {
            return false;
        }
        let Some(receiver) = call.receiver else { return false };
        expr = unparen(receiver);
    }
    false
}

/// Whether an argument is a `FileDescriptor`: one of its constants, or a variable declared
/// with the type.
fn on_descriptor(scopes: &Scopes<'_>, arg: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    if arg.kind() == tx0_java::kind::FIELD_ACCESS {
        return arg
            .first_child()
            .and_then(tx0_syntax::SyntaxNode::last_token)
            .is_some_and(|t| t.text() == b"FileDescriptor");
    }
    scopes
        .variable_of(arg)
        .and_then(|v| v.ty)
        .is_some_and(|t| t.kind() == CLASS_TYPE && names_type(scopes, t, "java.io.FileDescriptor"))
}

/// Whether an argument names a file: a string, or a `File` made in place.
fn names_file(scopes: &Scopes<'_>, arg: SyntaxNode<'_>) -> bool {
    type_of(scopes, arg) == Some(STRING) || is_file_object(scopes, arg)
}

/// Whether an argument is a `File` or `Path` made in place: `new File(...)`,
/// `Paths.get(...)` or `Path.of(...)`.
fn is_file_object(scopes: &Scopes<'_>, arg: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    if arg.kind() == NEW_EXPR {
        return arg.child(CLASS_TYPE).is_some_and(|t| names_type(scopes, t, "java.io.File"));
    }
    static_call(scopes, arg, "java.nio.file.Paths", &["get"])
        || static_call(scopes, arg, "java.nio.file.Path", &["of"])
}

/// Whether a call reads or writes a stream passed to it without closing it.
fn consumes(scopes: &Scopes<'_>, call: &Call<'_>, node: SyntaxNode<'_>) -> bool {
    let Some(receiver) = call.receiver.map(unparen) else { return false };
    if ["load", "loadFromXML", "store", "storeToXML"].iter().any(|m| call.named(m)) {
        return of_class(scopes, receiver, &["java.util.Properties", "java.security.KeyStore"]);
    }
    if call.named("fromJson") {
        return of_class(scopes, receiver, &["com.google.gson.Gson"]);
    }
    static_call(scopes, node, "javax.imageio.ImageIO", &["read"])
        || static_call(scopes, node, "java.nio.file.Files", &["copy"])
        || static_call(
            scopes,
            node,
            "org.apache.commons.io.IOUtils",
            &["toString", "toByteArray", "readLines", "copy", "copyLarge", "contentEquals", "write"],
        )
        || static_call(scopes, node, "com.google.common.io.ByteStreams", &["toByteArray", "copy", "exhaust"])
        || static_call(scopes, node, "com.google.common.io.CharStreams", &["toString", "readLines", "copy"])
}

/// Whether an expression is an object of one of the classes: a variable declared with it
/// or an instance made in place.
fn of_class(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, classes: &[&str]) -> bool {
    let ty = match expr.kind() {
        k if k == NEW_EXPR => {
            if expr.child(tx0_java::kind::CLASS_BODY).is_some() {
                return false;
            }
            expr.child(CLASS_TYPE)
        }
        k if k == NAME_REF => match scopes.resolve(expr) {
            Target::Variable(v) => v.ty,
            Target::Unknown => None,
        },
        _ => scopes.variable_of(expr).and_then(|v| v.ty),
    };
    let Some(ty) = ty.filter(|t| t.kind() == CLASS_TYPE) else { return false };
    // A subclass of the project may close what it reads; only the classes themselves.
    simple_name(ty).is_some() && classes.iter().any(|q| names_type(scopes, ty, q))
}
