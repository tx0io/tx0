use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::*;

declare! {
    /// The file system functions of `std::fs` and `std::process::Command::output` wait for
    /// the disk or the child process on the calling thread. In an async body that thread
    /// belongs to the executor, and every task scheduled on it stalls until the call
    /// returns: a slow disk, a network file system or a long command then holds up
    /// unrelated requests. The runtime's own versions, as `tokio::fs` and
    /// `tokio::process`, or `spawn_blocking` around the call keep the executor free.
    ///
    /// Reported for the `std::fs` functions that read, write, copy or walk (`read`,
    /// `read_to_string`, `write`, `copy`, `read_dir`, `remove_dir_all`), `File::open` and
    /// `File::create`, and `status` and `output` on a `std::process::Command`, in an async
    /// function, block or closure of library code, other than tests. Programs and their
    /// `main` are left out, as are quick metadata calls. In files that use an async file
    /// system module, only paths that start with `std::` are taken as blocking.
    BlockingIoInAsync, "blocking-io-in-async", Strict, Warning, ["performance", "concurrency"],
    "an async body does file or process I/O through `std`, which blocks the executor's thread"
}

/// Functions of `std::fs` that move file contents or walk directories, as opposed to the
/// quick metadata calls, which are usually left on the executor on purpose.
const FS_FUNCTIONS: [&str; 6] = ["read", "read_to_string", "write", "copy", "read_dir", "remove_dir_all"];

impl BlockingIoInAsync {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("async") || !library_file(cx.path()) {
            return;
        }
        let async_fs = cx.text_has("tokio::fs")
            || cx.text_has("async_std::fs")
            || cx.text_has("smol::fs")
            || cx.text_has("async_fs")
            || cx.text_has("fs_err::tokio")
            || cx.text_has("compio");
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some(path) = c.path() else { continue };
            let mut segments = path.rsplit("::");
            let (Some(last), Some(owner)) = (segments.next(), segments.next()) else { continue };
            let blocking = match owner {
                "fs" => FS_FUNCTIONS.contains(&last),
                "File" => matches!(last, "open" | "create"),
                _ => false,
            };
            if !blocking
                || (async_fs && !path.starts_with("std::"))
                || awaited(call)
                || !runs_on_executor(cx, call)
            {
                continue;
            }
            cx.report(call, format!("`{path}` blocks the executor's thread while it waits for the disk"))
                .note("use the runtime's async file system API, or move the call into `spawn_blocking`")
                .emit();
        }
        if !cx.text_has("Command") || async_process_file(cx) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(m) = MethodCall::of(call) else { continue };
            if !matches!(text(m.name), "status" | "output") || m.arg_count() != 0 {
                continue;
            }
            if !is_command(cx, &scopes, m.receiver) || awaited(call) || !runs_on_executor(cx, call) {
                continue;
            }
            let method = text(m.name).to_string();
            report_at(
                cx,
                m.name,
                format!("`Command::{method}` blocks the executor's thread until the process ends"),
            )
            .note("use the runtime's process API, as `tokio::process::Command`, or `spawn_blocking`")
            .emit();
        }
    }
}

/// Whether the call's result is awaited, which no blocking function's is.
fn awaited(call: SyntaxNode<'_>) -> bool {
    call.parent().is_some_and(|p| p.kind() == AWAIT_EXPR)
}

/// Whether the call runs in an async body that is not `main` and not a test.
fn runs_on_executor(cx: &Context<'_>, call: SyntaxNode<'_>) -> bool {
    if !in_async(call) || in_test(cx, call) {
        return false;
    }
    let Some(body) = enclosing_body(call) else { return false };
    !(body.kind() == FN && item_name(body) == Some("main"))
}
