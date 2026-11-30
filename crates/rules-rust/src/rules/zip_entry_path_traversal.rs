use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::*;

declare! {
    /// The names of the entries of a zip or tar archive come from whoever made the
    /// archive. A name such as `../../.bashrc` or `/etc/cron.d/x`, joined to the target
    /// directory, writes outside it when the archive is extracted (CWE-22). The `zip`
    /// crate's `enclosed_name` returns only names that stay inside, and the `tar` crate's
    /// `unpack_in` checks the path itself.
    ///
    /// Reported where the raw name of a zip entry (`name()`) or the path of a tar entry
    /// (`path()`) is joined to a directory or opened as a file, in files that use the
    /// archive's type, when the entry is a local bound from `by_index` or `by_name` (zip)
    /// or from the archive's `entries` (tar).
    ZipEntryPathTraversal, "zip-entry-path-traversal", Recommended, Warning, ["security", "cwe-22"],
    "the name of an archive entry is used as a path without checking that it stays in the target directory"
}

impl ZipEntryPathTraversal {
    fn run(cx: &mut Context<'_>) {
        let zip = cx.text_has("ZipArchive") || cx.text_has("by_index");
        let tar = cx.text_has("tar::") && cx.text_has("entries");
        if !zip && !tar {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(m) = MethodCall::of(call) else { continue };
            if m.named("join") && m.arg_count() == 1 {
                let Some(arg) = m.arguments().next() else { continue };
                check(cx, &scopes, arg, zip, tar);
            }
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let opens = c.path_ends_with(&["File", "create"])
                || c.path_ends_with(&["Path", "new"])
                || c.path_ends_with(&["PathBuf", "from"])
                || c.path_ends_with(&["fs", "write"])
                || c.path_ends_with(&["fs", "create_dir_all"]);
            if !opens {
                continue;
            }
            let Some(arg) = c.arguments().next() else { continue };
            check(cx, &scopes, arg, zip, tar);
        }
    }
}

fn check(cx: &mut Context<'_>, scopes: &Scopes, arg: SyntaxNode<'_>, zip: bool, tar: bool) {
    let Some((source, entry)) = entry_name(arg, zip, tar) else { return };
    if !archive_entry(cx, scopes, entry, source) {
        return;
    }
    if in_test(cx, arg) {
        return;
    }
    cx.report(
        arg,
        format!("the entry's `{source}` comes from the archive and may leave the target directory"),
    )
    .note(if source == "name()" {
        "use `enclosed_name()`, which rejects names that leave the directory"
    } else {
        "check that the path has no `..` or root component, or use `unpack_in`"
    })
    .emit();
}

/// Which raw entry name an argument is: `entry.name()` for zip, `entry.path()?` for tar,
/// borrowed or converted to a string.
fn entry_name(arg: SyntaxNode<'_>, zip: bool, tar: bool) -> Option<(&'static str, SyntaxNode<'_>)> {
    let mut expr = unparen(arg);
    if expr.kind() == REF_EXPR {
        expr = unparen(expr.first_child()?);
    }
    // `name().to_string()`, `name().to_owned()`.
    if let Some(m) = MethodCall::of(expr)
        && matches!(text(m.name), "to_string" | "to_owned" | "into_owned")
    {
        expr = unparen(m.receiver);
    }
    let m = MethodCall::of(unwrapped(expr))?;
    if m.arg_count() != 0 {
        return None;
    }
    match text(m.name) {
        "name" if zip && expr == unwrapped(expr) => Some(("name()", m.receiver)),
        "path" if tar && expr != unwrapped(expr) => Some(("path()", m.receiver)),
        _ => None,
    }
}

/// Whether the receiver of `name()` or `path()` is a local holding an archive entry: bound
/// by a `let` from `by_index` or `by_name` for zip, or by a `let` or `for` that mentions the
/// archive's `entries` or an `entry` for tar.
fn archive_entry(cx: &Context<'_>, scopes: &Scopes, receiver: SyntaxNode<'_>, source: &str) -> bool {
    let Some(binding) = scopes.binding_of(unparen(receiver)) else { return false };
    let decl = cx.tree().node(binding.decl);
    if source == "name()" {
        let Some(statement) = decl.ancestors().find(|a| a.kind() == LET_STMT) else { return false };
        let text = one_line_cut(cx, statement);
        return text.contains("by_index") || text.contains("by_name");
    }
    let Some(statement) = decl.ancestors().find(|a| matches!(a.kind(), LET_STMT | FOR_EXPR)) else {
        return false;
    };
    let head = if statement.kind() == FOR_EXPR {
        statement
            .children()
            .filter(|c| c.kind() != BLOCK)
            .map(|c| one_line_cut(cx, c))
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        one_line_cut(cx, statement)
    };
    head.contains("entries") || head.contains("entry")
}
