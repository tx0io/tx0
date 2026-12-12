use tx0_diagnostics::{Applicability, Edit};
use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::literal_keyword;

rule! {
    /// `function f(Foo $x = null)`: a default of `null` makes the type nullable without
    /// saying so in the type. PHP 8.4 deprecates this; the type is written `?Foo`, or with
    /// `|null` in a union, which the fix does.
    ImplicitNullableParameter,
    "implicit-nullable-parameter",
    Recommended,
    Warning,
    ["maintainability"],
    "a parameter's type is nullable only through its `null` default",
}

/// Whether a type already allows `null`.
fn allows_null(ty: SyntaxNode<'_>) -> bool {
    match ty.kind() {
        NULLABLE_TYPE => true,
        NAMED_TYPE => matches!(ty.text().to_ascii_lowercase().as_slice(), b"mixed" | b"null"),
        UNION_TYPE | PAREN_TYPE => ty.children().any(allows_null),
        _ => false,
    }
}

/// Whether a parameter after `param` in the same list has neither a default nor `...`.
fn required_after(param: SyntaxNode<'_>) -> bool {
    std::iter::successors(param.next_sibling(), |p| p.next_sibling())
        .filter(|p| p.kind() == PARAM)
        .any(|p| !p.child_tokens().any(|t| t.kind() == EQ || t.kind() == DOT3))
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("null") && !cx.text_has("NULL") {
        return;
    }
    let mut found = Vec::new();
    for param in cx.nodes_of(PARAM) {
        let Some(ty) = param
            .children()
            .find(|c| matches!(c.kind(), NAMED_TYPE | NULLABLE_TYPE | UNION_TYPE | INTERSECTION_TYPE))
        else {
            continue;
        };
        let Some(default) = param.children().filter(|c| c.kind() != ATTRIBUTE_LIST).last() else { continue };
        if default == ty || literal_keyword(default) != Some(NULL_KW) || allows_null(ty) {
            continue;
        }
        let range = ty.text_range();
        // Before a required parameter `?Foo $x = null` is itself deprecated (optional
        // before required, since PHP 8.3), while `Foo $x = null` was exempt: there the
        // type is not rewritten.
        let edit = if required_after(param) {
            None
        } else {
            match ty.kind() {
                NAMED_TYPE => Some(Edit {
                    span: tx0_diagnostics::Span::new(range.start, range.start),
                    replacement: "?".to_owned(),
                }),
                UNION_TYPE => Some(Edit {
                    span: tx0_diagnostics::Span::new(range.end, range.end),
                    replacement: "|null".to_owned(),
                }),
                _ => None,
            }
        };
        found.push((param, String::from_utf8_lossy(ty.text()).into_owned(), edit));
    }
    for (param, ty, edit) in found {
        let report = cx
            .report(param, format!("the type `{ty}` is made nullable by the default `null`"))
            .note("implicitly nullable types are deprecated since PHP 8.4");
        match edit {
            Some(edit) => report.fix(Applicability::Safe, "write the type as nullable", vec![edit]).emit(),
            None => report.emit(),
        }
    }
}
