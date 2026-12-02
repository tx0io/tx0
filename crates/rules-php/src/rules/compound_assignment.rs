use tx0_diagnostics::Applicability;
use tx0_php::kind::*;
use tx0_rule::{Context, replace};

use crate::syntax::{may_vary, operation, same_tokens_any_case};

rule! {
    /// `$total = $total + $price;` or `$name = $name ?? 'x';`: the compound forms `+=`,
    /// `.=`, `??=` and the like say the same without writing the target twice. The fix
    /// rewrites the assignment; targets with calls in them, which would be evaluated once
    /// instead of twice, are left alone, and so are elements combined with `|`, `&` or `^`,
    /// which may be bytes of a string, where PHP refuses the compound forms.
    CompoundAssignment,
    "compound-assignment",
    All,
    Note,
    ["style"],
    "an assignment repeats its target where a compound operator would do",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for assign in cx.nodes_of(ASSIGN_EXPR) {
        let Some(outer) = operation(assign) else { continue };
        if outer.op.kind() != EQ || assign.child_token(AMP).is_some() || may_vary(outer.left) {
            continue;
        }
        let Some(inner) = operation(outer.right) else { continue };
        if outer.right.kind() != BINARY_EXPR || !same_tokens_any_case(inner.left, outer.left) {
            continue;
        }
        let op = String::from_utf8_lossy(inner.op.text()).into_owned();
        if !matches!(
            op.as_str(),
            "+" | "-" | "*" | "/" | "." | "%" | "**" | "??" | "|" | "&" | "^" | "<<" | ">>"
        ) {
            continue;
        }
        // `$s[$i] = $s[$i] | chr(0x80)`: on a string offset the compound forms are a fatal
        // error, and the bitwise operators are what code does to bytes of a string.
        if outer.left.kind() == INDEX_EXPR && matches!(op.as_str(), "|" | "&" | "^") {
            continue;
        }
        let rewrite = format!("{} {op}= {}", cx.text_of(outer.left).trim(), cx.text_of(inner.right).trim());
        found.push((assign, op, rewrite));
    }
    for (assign, op, rewrite) in found {
        cx.report(assign, format!("this can be written with `{op}=`"))
            .fix(Applicability::Safe, format!("use `{op}=`"), vec![replace(assign, rewrite)])
            .emit();
    }
}
