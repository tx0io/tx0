//! What the rules about `database/sql` share: the calls that run a statement given as a
//! constant.

use tx0_go::kind::CALL_EXPR;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::scope::{self, Scopes, Target};
use crate::syntax::{arguments, method_call, spreads, unparen};

/// A call of `Query`, `QueryRow`, `Exec` or their `Context` forms whose statement is a
/// constant string.
pub(crate) struct Statement<'a> {
    pub(crate) call: SyntaxNode<'a>,
    pub(crate) method: &'a [u8],
    /// The text of the statement.
    pub(crate) text: Vec<u8>,
    /// The arguments after the statement, unless the call passes `args...`.
    pub(crate) args: Option<usize>,
}

/// The calls of a file that imports `database/sql` that run a constant statement on a
/// value, not a package.
pub(crate) fn statements<'a>(cx: &Context<'a>, scopes: &Scopes<'_>) -> Vec<Statement<'a>> {
    if !scope::imports(cx.tree(), b"database/sql") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for call in cx.nodes_of(CALL_EXPR) {
        let Some((receiver, method)) = method_call(call) else { continue };
        let at = match method {
            b"Query" | b"QueryRow" | b"Exec" => 0,
            b"QueryContext" | b"QueryRowContext" | b"ExecContext" => 1,
            _ => continue,
        };
        if matches!(scopes.resolve(unparen(receiver)), Target::Import(_)) {
            continue;
        }
        let args = arguments(call);
        let Some(text) = args.get(at).and_then(|s| scopes.constant_string(*s)) else { continue };
        let rest = (!spreads(call)).then(|| args.len() - at - 1);
        out.push(Statement { call, method, text, args: rest });
    }
    out
}

/// The first keyword of a statement, in upper case, after spaces and comments.
pub(crate) fn keyword(text: &[u8]) -> Vec<u8> {
    let mut rest = text;
    loop {
        rest = rest.trim_ascii_start();
        if let Some(line) = rest.strip_prefix(b"--") {
            rest = line.iter().position(|&b| b == b'\n').map_or(&[][..], |i| &line[i..]);
        } else if let Some(block) = rest.strip_prefix(b"/*") {
            rest = block.windows(2).position(|w| w == b"*/").map_or(&[][..], |i| &block[i + 2..]);
        } else {
            break;
        }
    }
    rest.iter().take_while(|b| b.is_ascii_alphabetic()).map(u8::to_ascii_uppercase).collect()
}

/// Whether a statement starts with a keyword of SQL that reads or changes data.
pub(crate) fn is_sql(text: &[u8]) -> bool {
    matches!(
        keyword(text).as_slice(),
        b"SELECT" | b"INSERT" | b"UPDATE" | b"DELETE" | b"WITH" | b"REPLACE" | b"MERGE" | b"CALL" | b"UPSERT"
    )
}
