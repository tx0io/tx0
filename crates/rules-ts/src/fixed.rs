//! Whether the text a sink is given is fixed when the program is written: made only of
//! literals, numbers and, for the kind of sink, values quoted for it. Such a text cannot
//! carry what an attacker sends, so rules about commands, code and queries built at run
//! time leave it alone.

use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, ARROW_FUNCTION, BINARY_EXPR, CALL_EXPR, CONDITIONAL_EXPR, MEMBER_EXPR, NAME_REF, NEW_EXPR,
    TEMPLATE_EXPR,
};

use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{arguments, callee, constant, member, operation, unparen};

/// Where a text goes, which decides what quotes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sink {
    /// A command line for a shell.
    Shell,
    /// The text of an SQL statement: quoted identifiers and lists of placeholders.
    Sql,
    /// Code that is run: only literals.
    Code,
}

/// How far names and parts are followed; past it a text counts as built at run time.
const DEPTH: u8 = 12;

/// Functions whose result is a number, whatever they are given.
const NUMBERS: &[&str] = &["Number", "parseInt", "parseFloat"];

/// Functions that quote a value for a shell, by the names libraries give them.
const SHELL_QUOTES: &[&str] = &["quote", "shellQuote", "shellescape", "escapeShellArg", "escapeShell"];

/// Functions that quote an identifier for SQL, by the names database libraries give them.
const SQL_QUOTES: &[&str] = &[
    "escapeId",
    "escapeIdentifier",
    "quoteIdentifier",
    "quoteIdent",
    "quoteName",
    "quoteTable",
    "quoteColumn",
    "identifier",
    "ident",
];

/// Whether `expr` makes a text that is fixed when the code is written, or safe for `sink`.
pub(crate) fn is_fixed(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, sink: Sink) -> bool {
    fixed(scopes, expr, sink, DEPTH)
}

fn fixed(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, sink: Sink, depth: u8) -> bool {
    let Some(depth) = depth.checked_sub(1) else { return false };
    let expr = unparen(expr);
    if constant(expr).is_some() {
        return true;
    }
    match expr.kind() {
        // The substitutions of a template.
        k if k == TEMPLATE_EXPR || k == ARRAY_EXPR => expr.children().all(|n| fixed(scopes, n, sink, depth)),
        k if k == CONDITIONAL_EXPR => {
            let parts: Vec<_> = expr.children().collect();
            matches!(parts.as_slice(), [_, yes, no] if fixed(scopes, *yes, sink, depth) && fixed(scopes, *no, sink, depth))
        }
        k if k == BINARY_EXPR => operation(expr).is_some_and(|o| match o.operator {
            "+" => fixed(scopes, o.left, sink, depth) && fixed(scopes, o.right, sink, depth),
            // Arithmetic makes numbers.
            "-" | "*" | "/" | "%" | "**" | "|" | "&" | "<<" | ">>" => true,
            _ => false,
        }),
        k if k == MEMBER_EXPR => member(expr).is_some_and(|(_, name)| name == "length"),
        k if k == CALL_EXPR => call(scopes, expr, sink, depth),
        k if k == NAME_REF => const_value(scopes, expr).is_some_and(|v| fixed(scopes, v, sink, depth)),
        _ => false,
    }
}

fn call(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, sink: Sink, depth: u8) -> bool {
    let Some(target) = callee(expr) else { return false };
    let args = arguments(expr);
    let name = match member(target) {
        Some((receiver, method)) => {
            let receiver = unparen(receiver);
            match method {
                // `ids.map(() => "?").join(", ")`, `["ls", dir].join(" ")`.
                "join" => {
                    return elements_fixed(scopes, receiver, sink, depth)
                        && args.iter().all(|a| fixed(scopes, *a, sink, depth));
                }
                "toString" | "toFixed" | "trim" | "toLowerCase" | "toUpperCase" => {
                    return fixed(scopes, receiver, sink, depth);
                }
                _ => method,
            }
        }
        None if target.kind() == NAME_REF => std::str::from_utf8(target.text()).unwrap_or_default(),
        None => return false,
    };
    NUMBERS.contains(&name)
        || (name == "String" && args.len() == 1 && fixed(scopes, args[0], sink, depth))
        || (sink == Sink::Shell && SHELL_QUOTES.contains(&name))
        || (sink == Sink::Sql && SQL_QUOTES.contains(&name))
}

/// Whether every element of an array is fixed: an array of fixed values, a `map` to a
/// fixed value, or `Array(n).fill(value)` with a fixed value.
fn elements_fixed(scopes: &Scopes<'_>, array: SyntaxNode<'_>, sink: Sink, depth: u8) -> bool {
    let array = unparen(array);
    if array.kind() == ARRAY_EXPR {
        return fixed(scopes, array, sink, depth);
    }
    if array.kind() == NAME_REF {
        return const_value(scopes, array).is_some_and(|v| elements_fixed(scopes, v, sink, depth));
    }
    if array.kind() != CALL_EXPR && array.kind() != NEW_EXPR {
        return false;
    }
    let Some((_, method)) = callee(array).and_then(member) else { return false };
    let args = arguments(array);
    match method {
        "fill" => args.first().is_some_and(|v| fixed(scopes, *v, sink, depth)),
        "map" => args.first().map(|f| unparen(*f)).is_some_and(|f| {
            f.kind() == ARROW_FUNCTION
                && f.children().last().is_some_and(|body| fixed(scopes, body, sink, depth))
        }),
        _ => false,
    }
}

/// The initializer of the `const` a name refers to, if it is declared once as a plain name.
fn const_value<'a>(scopes: &Scopes<'a>, name: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
    let Target::Variable(var) = scopes.resolve(name) else { return None };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return None };
    if binding.kind != BindingKind::Const {
        return None;
    }
    let mut parts = binding.node.children();
    parts.next().filter(|n| n.kind() == tx0_ts::kind::NAME)?;
    parts.last().filter(|n| n.kind() != tx0_ts::kind::TYPE_ANNOTATION)
}
