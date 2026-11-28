use tx0_c::kind::{ASSIGN_EXPR, CALL_EXPR, FIELD_EXPR, FUNCTION_DEF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::{NodeId, SyntaxNode};

use super::{info, library_function};
use crate::facts::Calls;
use crate::scope::{DeclKind, Scopes};
use crate::syntax::{Call, unparen};

/// A function installed with `signal` or as the `sa_handler` of a `struct sigaction`
/// calls `printf`, `malloc`, `exit` or another function that is not async-signal-safe.
/// A signal can arrive while the program is inside the same function, whose locks and
/// data are then in an inconsistent state, so the handler may deadlock or corrupt memory.
///
/// The handler must be defined in the file; its direct calls of the C library's stdio,
/// allocation, `exit` and `syslog` functions are reported, which POSIX leaves out of the
/// list of functions safe in handlers.
pub(crate) struct SignalHandlerUnsafeCall(RuleInfo);

impl SignalHandlerUnsafeCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "signal-handler-unsafe-call",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-479"],
            "a signal handler calls a function that is not safe to call while a signal interrupts the program",
        ))
    }
}

impl Default for SignalHandlerUnsafeCall {
    fn default() -> Self {
        Self::new()
    }
}

const UNSAFE: &[&[u8]] = &[
    b"printf",
    b"fprintf",
    b"vprintf",
    b"vfprintf",
    b"puts",
    b"fputs",
    b"putchar",
    b"fputc",
    b"perror",
    b"malloc",
    b"calloc",
    b"realloc",
    b"free",
    b"strdup",
    b"exit",
    b"syslog",
    b"fopen",
    b"fclose",
    b"fflush",
    b"setlocale",
    b"localtime",
    b"strerror",
];

impl Rule for SignalHandlerUnsafeCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut handlers: Vec<NodeId> = Vec::new();
        if library_function(&scopes, b"signal") {
            for call in Calls::named(cx, &[b"signal"]) {
                if let Some(handler) = call.arguments().and_then(|a| a.get(1).copied()) {
                    handlers.extend(defined(&scopes, handler));
                }
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(target) = assign.first_child().map(unparen).filter(|t| t.kind() == FIELD_EXPR) else {
                continue;
            };
            let field = target.last_token().map_or(&b""[..], |t| t.text());
            if (field == b"sa_handler" || field == b"sa_sigaction")
                && let Some(value) = assign.children().nth(1)
            {
                handlers.extend(defined(&scopes, value));
            }
        }
        handlers.sort();
        handlers.dedup();
        let tree = cx.tree();
        for id in handlers {
            let handler = tree.node(id);
            let name = super::defined_name(handler).map(|(n, _)| n).unwrap_or_default();
            for call in handler.descendants().filter(|n| n.kind() == CALL_EXPR).filter_map(Call::of) {
                if !UNSAFE.contains(&call.name()) || !library_function(&scopes, call.name()) {
                    continue;
                }
                let callee = String::from_utf8_lossy(call.name()).into_owned();
                cx.report(call.callee, format!("`{callee}` is not safe to call in the signal handler `{name}`"))
                    .note("a signal may interrupt the program inside the same function; set a `volatile sig_atomic_t` flag instead")
                    .emit();
            }
        }
    }
}

/// The definition of the function a handler expression names, if the file has it.
fn defined(scopes: &Scopes<'_>, handler: SyntaxNode<'_>) -> Option<NodeId> {
    let decl = scopes.decl_of(handler)?;
    (decl.kind == DeclKind::Function && decl.node.kind() == FUNCTION_DEF && decl.certain())
        .then(|| decl.node.id())
}
