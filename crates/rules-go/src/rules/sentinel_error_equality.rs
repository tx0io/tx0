use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ, FUNC_DECL, IDENT};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{import_name, method_call, operator, unparen};

/// `err == os.ErrNotExist`: the functions of `os`, `io/fs`, `context`, `database/sql` and
/// `net` return their sentinel errors wrapped more often than not, as `os.Open` returns a
/// `*PathError` that wraps `ErrNotExist`, and code between the call and the check may wrap
/// them again with `%w`. `==` compares with the sentinel itself and misses every wrapped
/// one; `errors.Is` follows the chain. Methods named `Is`, which `errors.Is` calls, compare
/// with `==` by design and are left alone, and so is `ctx.Err()`, which returns the
/// sentinels of `context` as they are.
///
/// The sentinel must be one of a list, resolved through the imports of the file. `io.EOF`
/// and the other errors that are returned as they are by convention are not on it. The fix
/// calls `errors.Is`, when the file imports `errors` under a name; it is unsafe because
/// code may depend on telling a wrapped error from the sentinel.
pub(crate) struct SentinelErrorEquality(RuleInfo);

impl SentinelErrorEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "sentinel-error-equality",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an error is compared with `==` to a standard sentinel error that is usually wrapped",
        ))
    }
}

impl Default for SentinelErrorEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SentinelErrorEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let errors = import_name(cx.tree(), b"errors");
        for compare in cx.nodes_of(BINARY_EXPR) {
            let negated = match operator(compare) {
                Some(k) if k == EQ_EQ => false,
                Some(k) if k == BANG_EQ => true,
                _ => continue,
            };
            let mut operands = compare.children();
            let (Some(left), Some(right)) = (operands.next(), operands.next()) else { continue };
            let (value, sentinel) = if is_sentinel(&scopes, right) {
                (left, right)
            } else if is_sentinel(&scopes, left) {
                (right, left)
            } else {
                continue;
            };
            // `ctx.Err()` returns the sentinels of `context` themselves, by its contract.
            let context_err = method_call(unparen(value)).is_some_and(|(_, m)| m == b"Err");
            if context_err {
                continue;
            }
            let in_is_method = compare
                .ancestors()
                .find(|n| n.kind() == FUNC_DECL)
                .and_then(|f| f.child_token(IDENT))
                .is_some_and(|name| name.text() == b"Is");
            if in_is_method {
                continue;
            }
            let name = cx.text_of(unparen(sentinel)).to_owned();
            let value = cx.text_of(value);
            let mut report = cx
                .report(compare, format!("`{}` misses a wrapped `{name}`", if negated { "!=" } else { "==" }))
                .note("`errors.Is` also finds the sentinel inside wrapped errors");
            if let Some(errors) = &errors {
                let call = format!("{}{errors}.Is({}, {name})", if negated { "!" } else { "" }, value);
                report = report.fix(
                    Applicability::Unsafe,
                    format!("call `{errors}.Is`"),
                    vec![replace(compare, call)],
                );
            }
            report.emit();
        }
    }
}

/// Sentinel errors of the standard library that callers usually receive wrapped.
const SENTINELS: [(&str, &[&str]); 5] = [
    ("context", &["Canceled", "DeadlineExceeded"]),
    ("database/sql", &["ErrConnDone", "ErrNoRows", "ErrTxDone"]),
    ("io/fs", &["ErrClosed", "ErrExist", "ErrInvalid", "ErrNotExist", "ErrPermission"]),
    ("net", &["ErrClosed"]),
    ("os", &["ErrClosed", "ErrDeadlineExceeded", "ErrExist", "ErrInvalid", "ErrNotExist", "ErrPermission"]),
];

fn is_sentinel(scopes: &Scopes<'_>, expr: tx0_syntax::SyntaxNode<'_>) -> bool {
    let Some((package, member)) = scopes.imported(unparen(expr)) else { return false };
    SENTINELS.iter().any(|(p, names)| p.as_bytes() == package && names.iter().any(|n| n.as_bytes() == member))
}
