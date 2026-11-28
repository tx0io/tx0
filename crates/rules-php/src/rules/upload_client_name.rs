use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{calls, string_value, unparen, variable_name};

rule! {
    /// `move_uploaded_file($tmp, 'uploads/' . $_FILES['f']['name'])`: the file name of an
    /// upload is whatever the client sent, so it can end in `.php` and be run by the
    /// server, or contain `../` and land elsewhere. Make up the stored name and choose
    /// the extension from an allowed list.
    UploadClientName,
    "upload-client-name",
    Default,
    Error,
    ["security", "cwe-434"],
    "an uploaded file is stored under the name the client sent",
}

/// Whether `expr` holds `$_FILES[...]['name']`, directly, through concatenation or
/// interpolation, or through a variable assigned from it earlier in the function.
fn client_name(expr: SyntaxNode<'_>, assignments: &[(String, u32, SyntaxNode<'_>)], depth: u32) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        INDEX_EXPR => {
            let key = expr.children().nth(1).and_then(string_value);
            let base = expr.first_child();
            let files = base.is_some_and(|b| {
                b.kind() == INDEX_EXPR && b.first_child().and_then(variable_name) == Some("_FILES")
            });
            files && key.as_deref() == Some("name")
        }
        BINARY_EXPR | INTERPOLATED_STRING | INTERPOLATION => {
            expr.children().any(|c| client_name(c, assignments, depth))
        }
        VARIABLE if depth > 0 => {
            let Some(name) = variable_name(expr) else { return false };
            let at = expr.text_range().start;
            assignments
                .iter()
                .rev()
                .find(|(n, start, _)| n == name && *start < at)
                .is_some_and(|(_, _, value)| client_name(*value, assignments, depth - 1))
        }
        _ => false,
    }
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("move_uploaded_file") {
        return;
    }
    let assignments: Vec<(String, u32, SyntaxNode<'_>)> = cx
        .nodes_of(ASSIGN_EXPR)
        .filter_map(|a| {
            let target = a.first_child()?;
            Some((variable_name(target)?.to_owned(), a.text_range().start, a.children().nth(1)?))
        })
        .collect();
    let found: Vec<_> = calls(cx)
        .filter(|c| c.name() == "move_uploaded_file")
        .filter_map(|c| c.arg(1).filter(|a| client_name(*a, &assignments, 3)).map(|a| (c.node, a)))
        .collect();
    for (call, arg) in found {
        cx.report(arg, "the stored file keeps the name the client sent")
            .label(call, "the upload is stored here")
            .note("make up the file name and pick the extension from an allowed list")
            .emit();
    }
}
