use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};
use tx0_rust::kind::{
    BLOCK, CALL_EXPR, CLOSURE_EXPR, FN, IDENT, METHOD_CALL_EXPR, NAME, RET_TYPE, RETURN_EXPR, TRY_EXPR,
};
use tx0_syntax::SyntaxNode;

use crate::syntax::Call;
use crate::syntax::one_line_cut;

declare! {
    /// `Ok(x?)` as the value of a function unwraps `x` only to wrap it again; `x` does the
    /// same when the error types agree. `?` converts the error otherwise, so `Ok(x?)` is
    /// reported only where `x` calls a function of the file, or of `std::fs`, whose error
    /// type is written as the function's own. `Some(x?)` converts nothing. Reported for the
    /// tail of a function body and for `return`.
    NeedlessQuestionMark, "needless-question-mark", Strict, Note, ["style"],
    "`Ok(x?)` or `Some(x?)` is returned where `x` would do"
}

impl NeedlessQuestionMark {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some(path) = c.path() else { continue };
            if path != "Ok" && path != "Some" {
                continue;
            }
            // `Ok::<_, E>(x?)` names the error type the `?` converts to: `x` alone would not
            // convert, and often would not infer.
            if c.callee.descendants().any(|n| n.kind() == tx0_rust::kind::GENERIC_ARGS) {
                continue;
            }
            let args: Vec<_> = c.arguments().collect();
            let [arg] = args.as_slice() else { continue };
            if arg.kind() != TRY_EXPR {
                continue;
            }
            let returned = call.parent().is_some_and(|p| {
                p.kind() == RETURN_EXPR
                    || (p.kind() == BLOCK
                        && p.children().last() == Some(call)
                        && p.parent().is_some_and(|f| f.kind() == FN || f.kind() == CLOSURE_EXPR))
            });
            if !returned {
                continue;
            }
            let Some(inner) = arg.first_child() else { continue };
            if path == "Ok" && !same_error(cx, call, inner) {
                continue;
            }
            let text = one_line_cut(cx, inner);
            let edit = replace(call, cx.text_of(inner));
            cx.report(call, format!("`{path}({text}?)` is `{text}` when the error types agree"))
                .fix(Applicability::Unsafe, format!("replace with `{text}`"), vec![edit])
                .emit();
        }
    }
}

/// Whether the function that `call` returns from and the function that `inner` calls are
/// written with the same error type.
fn same_error(cx: &Context<'_>, call: SyntaxNode<'_>, inner: SyntaxNode<'_>) -> bool {
    let Some(func) = call.ancestors().find(|a| a.kind() == FN || a.kind() == CLOSURE_EXPR) else {
        return false;
    };
    let Some(own) = func.child(RET_TYPE).and_then(|r| error_of(cx.text_of(r))) else { return false };
    let (name, std_fs) = match inner.kind() {
        k if k == CALL_EXPR => {
            let Some(path) = Call::of(inner).and_then(|c| c.path()) else { return false };
            let std_fs = path.starts_with("std::fs::") || path.starts_with("fs::");
            (path.rsplit("::").next().unwrap_or_default().to_owned(), std_fs)
        }
        k if k == METHOD_CALL_EXPR => {
            let Some(name) = inner.child_token(IDENT) else { return false };
            (String::from_utf8_lossy(name.text()).into_owned(), false)
        }
        _ => return false,
    };
    if std_fs {
        return own == "io";
    }
    let mut found = false;
    for f in cx.nodes_of(FN) {
        if f.child(NAME).is_none_or(|n| n.text() != name.as_bytes()) {
            continue;
        }
        match f.child(RET_TYPE).and_then(|r| error_of(cx.text_of(r))) {
            Some(e) if e == own => found = true,
            _ => return false,
        }
    }
    found
}

/// The error type of a return type, `-> Result<T, E>` as `E` without spaces, the
/// `Result` of a module or crate with one argument as its path (`io::Result<T>` as `io`,
/// `Result<T>` as `Result`), and `std::io::Error` as `io`. `None` for other types.
fn error_of(ret: &str) -> Option<String> {
    let ty: String =
        ret.trim_start().trim_start_matches("->").chars().filter(|c| !c.is_whitespace()).collect();
    let open = ty.find('<')?;
    let name = &ty[..open];
    if name != "Result" && !name.ends_with("::Result") {
        return None;
    }
    let inner = ty[open + 1..].strip_suffix('>')?;
    let mut depth = 0i32;
    let mut comma = None;
    for (i, c) in inner.char_indices() {
        match c {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 && comma.is_none() => comma = Some(i),
            _ => {}
        }
    }
    let error = match comma {
        Some(i) => inner[i + 1..].trim_end_matches(',').to_owned(),
        None => name.strip_suffix("::Result").map_or_else(|| name.to_owned(), str::to_owned),
    };
    Some(match error.as_str() {
        "std::io::Error" | "io::Error" | "std::io" => "io".to_owned(),
        _ => error,
    })
}
