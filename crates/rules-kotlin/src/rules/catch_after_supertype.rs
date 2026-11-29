use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Catch clauses are tried in order. After `catch (e: Exception)`, a `catch (e:
/// IOException)` is never reached, since the first clause already took every exception.
/// Reported for the exception classes of the Kotlin and Java standard libraries whose
/// hierarchy is known.
pub(crate) struct CatchAfterSupertype(RuleInfo);

impl CatchAfterSupertype {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-after-broader-catch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `catch` clause follows one for a supertype of its exception, so it never runs",
        ))
    }
}

impl Default for CatchAfterSupertype {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchAfterSupertype {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(TRY_EXPR) {
            let mut seen: Vec<&str> = Vec::new();
            for clause in node.children().filter(|c| c.kind() == CATCH_CLAUSE) {
                let Some(param) = clause.child(PARAM) else { continue };
                let Some(caught) = declared_type(param).and_then(type_name) else { continue };
                if let Some(broader) = seen.iter().find(|s| is_subtype(caught, s)) {
                    cx.report(param, format!("`{caught}` is caught by the earlier `catch` for `{broader}`"))
                        .emit();
                }
                seen.push(caught);
            }
        }
    }
}

/// Whether `class` is a subtype of `ancestor` among the well-known exception classes.
fn is_subtype(class: &str, ancestor: &str) -> bool {
    let mut current = class;
    for _ in 0..8 {
        let Some(parent) = parent_of(current) else { return false };
        if parent == ancestor {
            return true;
        }
        current = parent;
    }
    false
}

fn parent_of(class: &str) -> Option<&'static str> {
    Some(match class {
        "Exception" | "Error" => "Throwable",
        "RuntimeException"
        | "IOException"
        | "InterruptedException"
        | "ReflectiveOperationException"
        | "TimeoutException"
        | "ExecutionException"
        | "GeneralSecurityException"
        | "ParseException"
        | "SQLException"
        | "CloneNotSupportedException" => "Exception",
        "IllegalArgumentException"
        | "IllegalStateException"
        | "IndexOutOfBoundsException"
        | "NullPointerException"
        | "UnsupportedOperationException"
        | "ArithmeticException"
        | "ClassCastException"
        | "NoSuchElementException"
        | "ConcurrentModificationException"
        | "SecurityException"
        | "DateTimeException"
        | "UncheckedIOException" => "RuntimeException",
        "NumberFormatException" | "IllegalCharsetNameException" => "IllegalArgumentException",
        "CancellationException" => "IllegalStateException",
        "ArrayIndexOutOfBoundsException" | "StringIndexOutOfBoundsException" => "IndexOutOfBoundsException",
        "FileNotFoundException"
        | "EOFException"
        | "SocketException"
        | "UnknownHostException"
        | "MalformedURLException"
        | "SocketTimeoutException"
        | "InterruptedIOException"
        | "SSLException" => "IOException",
        "ConnectException" | "BindException" => "SocketException",
        "ClassNotFoundException"
        | "NoSuchMethodException"
        | "NoSuchFieldException"
        | "InstantiationException"
        | "IllegalAccessException"
        | "InvocationTargetException" => "ReflectiveOperationException",
        "OutOfMemoryError" | "StackOverflowError" => "VirtualMachineError",
        "VirtualMachineError" | "AssertionError" | "NotImplementedError" | "LinkageError" => "Error",
        _ => return None,
    })
}
