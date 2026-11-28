use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::variable_name;

rule! {
    /// `$name = trim($a); $name = trim($b);`: a variable is assigned and then assigned
    /// again in the next statement without the first value being read, so the first value
    /// is lost. Usually the second assignment was meant for another variable, or meant to
    /// build on the first.
    OverwrittenAssignment,
    "overwritten-assignment",
    Default,
    Error,
    ["bug"],
    "a variable is assigned twice in a row without the first value being used",
}

/// The variable and value of a plain assignment statement.
fn assignment(stmt: SyntaxNode<'_>) -> Option<(&str, SyntaxNode<'_>, SyntaxNode<'_>)> {
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    let expr = stmt.first_child()?;
    if expr.kind() != ASSIGN_EXPR
        || expr.child_tokens().next()?.kind() != EQ
        || expr.child_token(AMP).is_some()
    {
        return None;
    }
    let target = expr.first_child()?;
    let value = expr.children().nth(1)?;
    Some((variable_name(target)?, target, value))
}

/// Whether `name` is declared `global` or `static` in the function around `block`, where
/// the functions called in between can read the first value.
fn global(block: SyntaxNode<'_>, name: &str) -> bool {
    let function = block.ancestors().find(|a| crate::syntax::FUNCTIONS.contains(&a.kind())).unwrap_or(block);
    function
        .descendants()
        .filter(|d| matches!(d.kind(), GLOBAL_STMT | STATIC_VAR))
        .any(|g| g.descendants().any(|v| variable_name(v) == Some(name)))
        || block.kind() == SOURCE_FILE
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for block in cx.nodes_of(BLOCK).chain(cx.nodes_of(SOURCE_FILE)).chain(cx.nodes_of(COLON_BLOCK)) {
        let statements: Vec<_> = block.children().collect();
        for pair in statements.windows(2) {
            let (Some((first, _, value)), Some((second, target, next))) =
                (assignment(pair[0]), assignment(pair[1]))
            else {
                continue;
            };
            if first != second || first == "this" || global(block, first) {
                continue;
            }
            // The second value reads the first, or the first assignment has the side
            // effect that matters and its value is a placeholder.
            let reads =
                next.descendants().chain(std::iter::once(next)).any(|n| variable_name(n) == Some(first))
                    || next.descendants().any(|n| {
                        n.kind() == VARIABLE_VARIABLE
                            || n.kind() == CALL_EXPR && n.text().starts_with(b"compact")
                    });
            let placeholder = matches!(crate::syntax::literal_keyword(value), Some(_))
                || value.kind() == ARRAY_EXPR && value.children().next().is_none()
                || crate::syntax::string_value(value).is_some_and(|s| s.is_empty())
                || crate::syntax::int_value(value).is_some();
            if !reads && !placeholder {
                found.push((target, first.to_owned()));
            }
        }
    }
    for (target, name) in found {
        cx.report(target, format!("`${name}` is assigned again before its value is used"))
            .note("the value assigned just before is lost")
            .emit();
    }
}
