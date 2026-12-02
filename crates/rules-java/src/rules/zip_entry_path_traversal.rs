use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    CLASS_TYPE, CONSTRUCTOR_DECL, DECLARATOR, METHOD_CALL, METHOD_DECL, NAME_REF, NEW_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::static_call;
use super::info;
use super::support::concat_operands;
use crate::decl::{names_type, simple_name};
use crate::scope::{Scopes, Target};
use crate::syntax::{Call, unparen};

/// ```java
/// ZipEntry entry;
/// while ((entry = zip.getNextEntry()) != null) {
///     File out = new File(target, entry.getName());
///     Files.copy(zip, out.toPath());
/// }
/// ```
///
/// The names in a zip, jar or tar archive can hold `../` or start with `/`, so a file made
/// from one may lie outside the target directory and overwrite any file the program may
/// write (CWE-22, "zip slip"). The usual check normalizes the result, or takes its canonical
/// path, and tests that it starts with the target directory.
///
/// Reported is a `File`, a `Path` of `Paths.get`, `Path.of` or `resolve`, or a file stream
/// made from the name of an archive entry, `getName()` on a `ZipEntry`, `JarEntry`, an
/// archive entry of Commons Compress or a variable named like an entry, directly, through a
/// local variable or in a concatenation, in a method that calls none of `getCanonicalPath`,
/// `getCanonicalFile`, `normalize`, `toRealPath`, `startsWith` or a helper named for the
/// check, as `checkDirectoryTraversal`, and does not test for `".."`. `Paths.get` and
/// `Path.of` of the name alone, and test code, are left alone.
pub(crate) struct ZipEntryPathTraversal(RuleInfo);

impl ZipEntryPathTraversal {
    pub(crate) fn new() -> Self {
        Self(info(
            "zip-entry-path-traversal",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-22"],
            "a file is created from the name of an archive entry without checking that it stays in the target directory",
        ))
    }
}

impl Default for ZipEntryPathTraversal {
    fn default() -> Self {
        Self::new()
    }
}

/// What a method calls or tests that keeps the path in the target directory.
const GUARDS: [&str; 12] = [
    "getCanonicalPath",
    "getCanonicalFile",
    "normalize",
    "toRealPath",
    "startsWith",
    "\"..\"",
    // Helpers that say what they check, as `checkDirectoryTraversal(target, path)`.
    "Traversal",
    "traversal",
    "ZipSlip",
    "zipSlip",
    "validatePath",
    "ensureWithin",
];

/// Classes whose construction makes a file, or opens one, from a path.
const FILES: [&str; 5] = [
    "java.io.File",
    "java.io.FileOutputStream",
    "java.io.FileInputStream",
    "java.io.FileWriter",
    "java.io.RandomAccessFile",
];

impl Rule for ZipEntryPathTraversal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL]).tokens(&["getName"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Test code unpacks the archives it made itself.
        if cx.in_test_file() || !cx.text_has("Entry") && !cx.text_has("entry") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for owner in cx.nodes_of(METHOD_DECL).chain(cx.nodes_of(CONSTRUCTOR_DECL)) {
            let body_text = String::from_utf8_lossy(owner.text());
            if !body_text.contains("getName") || GUARDS.iter().any(|g| body_text.contains(g)) {
                continue;
            }
            for node in owner.descendants() {
                let args: Vec<SyntaxNode<'_>> = if node.kind() == NEW_EXPR {
                    let Some(ty) = node.child(CLASS_TYPE) else { continue };
                    if !FILES.iter().any(|q| names_type(&scopes, ty, q)) {
                        continue;
                    }
                    node.child(tx0_java::kind::ARG_LIST).map(|a| a.children().collect()).unwrap_or_default()
                } else if let Some(call) = Call::of(node) {
                    // A path of the name alone names no target directory to leave.
                    let path_factory = (static_call(&scopes, node, "java.nio.file.Paths", &["get"])
                        || static_call(&scopes, node, "java.nio.file.Path", &["of"]))
                        && call.arg_count() > 1;
                    let resolve =
                        (call.named("resolve") || call.named("resolveSibling")) && call.receiver.is_some();
                    if !path_factory && !resolve {
                        continue;
                    }
                    call.arguments().collect()
                } else {
                    continue;
                };
                if args.iter().any(|a| carries_entry_name(&scopes, *a, 2)) {
                    found.push(node);
                }
            }
        }
        found.sort_by_key(|n| n.id());
        found.dedup();
        for node in found {
            cx.report(node, "the entry name can contain `../` and lead outside the target directory")
                .note("normalize the path and check that it starts with the target directory")
                .emit();
        }
    }
}

/// Whether an expression is, or holds, the name of an archive entry.
fn carries_entry_name(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, depth: u32) -> bool {
    let expr = unparen(expr);
    if is_entry_name(scopes, expr) {
        return true;
    }
    if depth == 0 {
        return false;
    }
    if expr.kind() == NAME_REF
        && let Target::Variable(var) = scopes.resolve(expr)
        && var.node.kind() == DECLARATOR
        && var.node.parent().is_some_and(|d| d.kind() == tx0_java::kind::LOCAL_VAR_DECL)
    {
        // A local assigned only once, at its declaration.
        let assigned = scopes.references(var).any(|t| {
            let name = t.parent();
            name.parent().and_then(super::facts::changed_by) == Some(name)
        });
        return !assigned
            && var
                .node
                .children()
                .last()
                .is_some_and(|init| init != expr && carries_entry_name(scopes, init, depth - 1));
    }
    let parts = concat_operands(expr);
    parts.len() > 1 && parts.into_iter().any(|p| carries_entry_name(scopes, p, depth - 1))
}

/// Whether an expression is `getName()` on an archive entry: a variable declared as a
/// `ZipEntry`, `JarEntry` or another class named `...ArchiveEntry`, or named like an entry.
fn is_entry_name(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let Some(call) = Call::of(expr) else { return false };
    if !call.named("getName") || call.arg_count() != 0 {
        return false;
    }
    let Some(receiver) = call.receiver.map(unparen) else { return false };
    if let Some(ty) = scopes.variable_of(receiver).and_then(|v| v.ty).filter(|t| t.kind() == CLASS_TYPE) {
        return names_type(scopes, ty, "java.util.zip.ZipEntry")
            || names_type(scopes, ty, "java.util.jar.JarEntry")
            || simple_name(ty).is_some_and(|n| n.ends_with(b"ArchiveEntry"));
    }
    receiver.kind() == NAME_REF && receiver.text().to_ascii_lowercase().ends_with(b"entry")
}
