use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ARG_LIST, ATTRIBUTE, ATTRIBUTE_ARG, ATTRIBUTE_ARGS, ATTRIBUTE_LIST, BLOCK, IDENT, METHOD_DECL, MODIFIERS,
    NAMED_TYPE, OBJECT_CREATION, SWITCH_SECTION,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{bool_value, calls_named, enclosing_body, in_test_code, name, text_has};
use crate::types::{type_child, type_text};

/// The error code of a failed Windows or POSIX call reaches .NET code only when the
/// marshaller saves it right after the call, which it does for a `[DllImport]` or
/// `[LibraryImport]` declared with `SetLastError = true`. Without it,
/// `Marshal.GetLastWin32Error()`, `Marshal.GetLastPInvokeError()` and `new Win32Exception()`
/// give whatever code some earlier call left behind, often 0, so the error is misreported.
///
/// Reported is a read of the last error in the statement of a call, or the statement after
/// it, of a native method declared in the file without `SetLastError = true`, when no
/// declaration of that name in the file sets it and no other native call of the file comes
/// in between. Tests are left alone.
pub(crate) struct LastErrorWithoutSetLastError(RuleInfo);

impl LastErrorWithoutSetLastError {
    pub(crate) fn new() -> Self {
        Self(info(
            "last-error-without-set-last-error",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the last native error is read after a call of a native method that does not save it",
        ))
    }
}

impl Default for LastErrorWithoutSetLastError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LastErrorWithoutSetLastError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["DllImport", "LibraryImport"])
            || !text_has(cx, &["LastWin32Error", "LastPInvokeError", "Win32Exception"])
        {
            return;
        }
        // For each native method name: whether some declaration of it saves the error.
        let mut natives: HashMap<&[u8], bool> = HashMap::new();
        for decl in cx.nodes_of(METHOD_DECL) {
            let Some(saves) = native_import(decl) else { continue };
            let Some(n) = name(decl) else { continue };
            *natives.entry(n).or_default() |= saves;
        }
        if natives.values().all(|saves| *saves) {
            return;
        }
        let names: Vec<String> = natives.keys().map(|n| String::from_utf8_lossy(n).into_owned()).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let native_calls: Vec<_> = calls_named(cx, &names).collect();
        let mut reads: Vec<(SyntaxNode<'_>, &str)> =
            calls_named(cx, &["GetLastWin32Error", "GetLastPInvokeError", "GetHRForLastWin32Error"])
                .filter(|c| {
                    c.receiver_is(&["Marshal"]) || c.receiver.is_some_and(|r| r.text().ends_with(b".Marshal"))
                })
                .map(|c| (c.node, "the last error is read"))
                .collect();
        for creation in cx.nodes_of(OBJECT_CREATION) {
            let empty = creation.child(ARG_LIST).is_none_or(|a| a.children().next().is_none());
            if empty
                && type_child(creation)
                    .map(type_text)
                    .is_some_and(|t| t.rsplit('.').next() == Some("Win32Exception"))
            {
                reads.push((creation, "`new Win32Exception()` reads the last error"));
            }
        }
        for (read, what) in reads {
            let body = enclosing_body(read).map(SyntaxNode::id);
            let start = read.text_range().start;
            // The native call that ends last before the read, as in `F(G())` the outer one.
            let Some(call) = native_calls
                .iter()
                .filter(|c| {
                    c.node.text_range().end <= start && enclosing_body(c.node).map(SyntaxNode::id) == body
                })
                .max_by_key(|c| c.node.text_range().end)
            else {
                continue;
            };
            if !adjacent(call.node, read) || in_test_code(cx, read) {
                continue;
            }
            if natives.get(call.name.text()).copied().unwrap_or(true) {
                continue;
            }
            let callee = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(
                read,
                format!("{what} after `{callee}`, which is declared without `SetLastError = true`"),
            )
            .label(call.node, "this native call does not save its error code")
            .note("declare the native method with `SetLastError = true`")
            .emit();
        }
    }
}

/// Whether a method is a `[DllImport]` or `[LibraryImport]` declaration, and if so whether
/// it sets `SetLastError` to anything but `false`.
fn native_import(decl: SyntaxNode<'_>) -> Option<bool> {
    let mut found = None;
    let attributes = decl
        .child(MODIFIERS)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|l| l.kind() == ATTRIBUTE_LIST)
        .flat_map(SyntaxNode::children)
        .filter(|a| a.kind() == ATTRIBUTE);
    for attribute in attributes {
        let Some(last) =
            attribute.child(NAMED_TYPE).and_then(|t| t.child_tokens().filter(|t| t.kind() == IDENT).last())
        else {
            continue;
        };
        let attr = last.text();
        if !matches!(
            attr,
            b"DllImport" | b"DllImportAttribute" | b"LibraryImport" | b"LibraryImportAttribute"
        ) {
            continue;
        }
        let saves = attribute
            .child(ATTRIBUTE_ARGS)
            .into_iter()
            .flat_map(SyntaxNode::children)
            .filter(|a| a.kind() == ATTRIBUTE_ARG)
            .any(|a| {
                a.child_tokens().any(|t| t.kind() == IDENT && t.text() == b"SetLastError")
                    && a.first_child().and_then(bool_value) != Some(false)
            });
        found = Some(found.unwrap_or(false) || saves);
    }
    found
}

/// Whether a read of the last error follows a call closely enough to be about it: within the
/// statement of the call, as in the body of `if (!Call())`, or in the statement right after.
fn adjacent(call: SyntaxNode<'_>, read: SyntaxNode<'_>) -> bool {
    let Some(statement) = call
        .ancestors()
        .find(|a| a.parent().is_some_and(|p| p.kind() == BLOCK || p.kind() == SWITCH_SECTION))
    else {
        return false;
    };
    let within = |s: SyntaxNode<'_>| read.ancestors().any(|a| a.id() == s.id());
    within(statement) || statement.next_sibling().is_some_and(within)
}
