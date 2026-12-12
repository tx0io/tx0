//! Whether the text a sink is given is fixed when the program is written: made only of
//! literals, numbers and, for the kind of sink, values quoted for it. Such a text cannot
//! carry what an attacker sends, so rules about commands, code and queries built at run
//! time leave it alone.

use tx0_python::kind::{
    ATTRIBUTE_EXPR, BINARY_EXPR, CALL_EXPR, COLON, COMP_FOR, CONDITIONAL_EXPR, FSTRING, GENERATOR_EXPR,
    LIST_COMP, LIST_EXPR, LITERAL, MINUS, NAME, PARAM, PERCENT, PLUS, REPLACEMENT_FIELD, SLASH, SLASH_SLASH,
    STAR, STRING, STRING_LIT, TUPLE_EXPR, UNARY_EXPR,
};
use tx0_syntax::SyntaxNode;

use crate::api::{Args, callee, sole_value};
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::unparen;

/// Where a text goes, which decides what quotes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sink {
    /// A command line for a shell: `shlex.quote` makes a value one word.
    Shell,
    /// The text of an SQL statement: quoted identifiers and lists of placeholders.
    Sql,
    /// Code that is run: only literals.
    Code,
}

/// How far names and parts are followed; past it a text counts as built at run time.
const DEPTH: u8 = 12;

/// Functions whose result is a number, whatever they are given.
const NUMBERS: &[&str] = &["int", "float", "len", "bool", "ord", "hex", "oct", "abs", "round"];

/// Functions whose result is random text of letters, digits, `-` and `_`, such as a table
/// name made with `secrets.token_hex(8)`.
const RANDOM: &[&str] = &["secrets.token_hex", "secrets.token_urlsafe", "uuid.uuid4", "uuid.uuid1"];

/// Types of parameters whose values are numbers or truth values.
const NUMBER_TYPES: &[&str] = &["int", "float", "bool"];

/// Functions that quote a value for a shell.
const SHELL_QUOTES: &[&str] = &["shlex.quote", "shlex.join", "pipes.quote"];

/// Methods that quote an identifier for SQL, as database layers name them.
const SQL_QUOTES: &[&[u8]] =
    &[b"quote_name", b"quote_ident", b"quote_identifier", b"quote_table", b"quote_column", b"identifier"];

/// Whether `expr` makes a text that is fixed when the code is written, or safe for `sink`.
pub(crate) fn is_fixed(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, sink: Sink) -> bool {
    fixed(scopes, expr, sink, DEPTH)
}

fn fixed(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, sink: Sink, depth: u8) -> bool {
    let Some(depth) = depth.checked_sub(1) else { return false };
    let expr = unparen(expr);
    match expr.kind() {
        k if k == LITERAL => true,
        k if k == STRING_LIT => expr
            .children()
            .filter(|f| f.kind() == FSTRING)
            .flat_map(|f| f.children().filter(|r| r.kind() == REPLACEMENT_FIELD).collect::<Vec<_>>())
            .all(|field| field.first_child().is_some_and(|value| fixed(scopes, value, sink, depth))),
        k if k == UNARY_EXPR => expr.first_child().is_some_and(|v| fixed(scopes, v, sink, depth)),
        k if k == TUPLE_EXPR || k == LIST_EXPR => expr.children().all(|n| fixed(scopes, n, sink, depth)),
        k if k == CONDITIONAL_EXPR => {
            // The condition does not reach the text, only the two values.
            let parts: Vec<_> = expr.children().collect();
            matches!(parts.as_slice(), [yes, _, no] if fixed(scopes, *yes, sink, depth) && fixed(scopes, *no, sink, depth))
        }
        k if k == GENERATOR_EXPR || k == LIST_COMP => {
            // `"?" for _ in values`: the element, whatever is iterated.
            expr.first_child().is_some_and(|e| e.kind() != COMP_FOR && fixed(scopes, e, sink, depth))
        }
        k if k == BINARY_EXPR => binary(scopes, expr, sink, depth),
        k if k == CALL_EXPR => call(scopes, expr, sink, depth),
        k if k == NAME => {
            sole_value(scopes, expr).is_some_and(|value| fixed(scopes, value, sink, depth))
                || number_parameter(scopes, expr)
        }
        _ => false,
    }
}

/// Whether a name is a parameter annotated as a number or truth value, as `limit: int = 10`.
fn number_parameter(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let Target::Variable(var) = scopes.resolve(name) else { return false };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return false };
    if binding.kind != BindingKind::Parameter
        || binding.node.kind() != PARAM
        || binding.node.child_token(COLON).is_none()
    {
        return false;
    }
    binding.node.first_child().is_some_and(|annotation| {
        annotation.kind() == NAME && NUMBER_TYPES.contains(&scopes.builtin(annotation).unwrap_or_default())
    })
}

fn binary(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, sink: Sink, depth: u8) -> bool {
    let mut parts = expr.children();
    let (Some(left), Some(right)) = (parts.next(), parts.next()) else { return false };
    let (left, right) = (unparen(left), unparen(right));
    if expr.child_token(PLUS).is_some() {
        return fixed(scopes, left, sink, depth) && fixed(scopes, right, sink, depth);
    }
    if expr.child_token(PERCENT).is_some() {
        if left.kind() != STRING_LIT || !fixed(scopes, left, sink, depth) {
            // The remainder of two numbers.
            return left.kind() == LITERAL && right.kind() == LITERAL;
        }
        return numbers_only(left) || fixed(scopes, right, sink, depth);
    }
    if expr.child_token(STAR).is_some() {
        // `"?, " * n` and `["%s"] * n` repeat a fixed text; numbers make numbers.
        return fixed(scopes, left, sink, depth) || fixed(scopes, right, sink, depth);
    }
    // Arithmetic makes numbers.
    expr.child_token(MINUS).is_some()
        || expr.child_token(SLASH).is_some()
        || expr.child_token(SLASH_SLASH).is_some()
}

fn call(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, sink: Sink, depth: u8) -> bool {
    let Some(target) = expr.first_child() else { return false };
    let Some(args) = Args::of(expr) else { return false };
    if args.unpacked {
        return false;
    }
    if target.kind() == ATTRIBUTE_EXPR {
        let method = target.last_token().map(tx0_syntax::SyntaxToken::text).unwrap_or_default();
        let receiver = target.first_child().map(unparen);
        let literal = receiver.is_some_and(|r| r.kind() == STRING_LIT && fixed(scopes, r, sink, depth));
        let values = || {
            args.positional.iter().all(|a| fixed(scopes, *a, sink, depth))
                && args.keywords.iter().all(|(_, v)| fixed(scopes, *v, sink, depth))
        };
        match method {
            b"format" | b"join" if literal => return values(),
            b"encode" | b"strip" | b"lower" | b"upper" if literal => return true,
            m if sink == Sink::Sql && SQL_QUOTES.contains(&m) => return true,
            // A dialect's placeholder for a parameter, as `db.timestamp_placeholder("now")`.
            m if sink == Sink::Sql && (m.ends_with(b"placeholder") || m.ends_with(b"placeholders")) => {
                return values();
            }
            _ => {}
        }
    }
    // `quote_name = connection.ops.quote_name`, then `quote_name(column)`.
    if sink == Sink::Sql && target.kind() == NAME && SQL_QUOTES.contains(&target.text()) {
        return true;
    }
    let Some(name) = callee(scopes, expr) else { return false };
    if NUMBERS.contains(&name.as_str()) || RANDOM.contains(&name.as_str()) {
        return true;
    }
    if sink == Sink::Shell && SHELL_QUOTES.contains(&name.as_str()) {
        return true;
    }
    if sink == Sink::Sql && name.rsplit('.').next().is_some_and(|m| SQL_QUOTES.contains(&m.as_bytes())) {
        return true;
    }
    name == "str" && args.positional.len() == 1 && fixed(scopes, args.positional[0], sink, depth)
}

/// Whether every conversion of a `%` format string makes a number, as in `"LIMIT %d"`.
fn numbers_only(format: SyntaxNode<'_>) -> bool {
    let mut text = Vec::new();
    for token in format.tokens().filter(|t| t.kind() == STRING) {
        text.extend_from_slice(token.text());
    }
    let mut seen = false;
    let mut rest = text.as_slice();
    while let Some(at) = rest.iter().position(|&b| b == b'%') {
        rest = &rest[at + 1..];
        // Flags, width and precision come before the conversion.
        let skip = rest.iter().take_while(|b| b"#0- +.123456789".contains(b)).count();
        rest = &rest[skip..];
        match rest.first() {
            Some(b'%') if skip == 0 => {}
            Some(b'd' | b'i' | b'u' | b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'x' | b'X' | b'o') => {
                seen = true;
            }
            _ => return false,
        }
        rest = rest.get(1..).unwrap_or_default();
    }
    seen
}
