use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};

use crate::syntax::{calls, string_value};

rule! {
    /// `call_user_func('strtolower', $s)`: when the function is a fixed name, calling it
    /// directly, `strtolower($s)`, is shorter, faster and visible to searches and tools.
    /// The fix writes the direct call.
    CallUserFuncLiteral,
    "call-user-func-literal",
    Strict,
    Note,
    ["style"],
    "`call_user_func` is called with a fixed function name",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("call_user_func(") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx).filter(|c| c.name() == "call_user_func" && !c.has_unusual_args()) {
        let Some(name) = call.arg(0).and_then(string_value) else { continue };
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '\\') {
            continue;
        }
        let args: Vec<_> = call.args().skip(1).map(|a| cx.text_of(a).trim().to_owned()).collect();
        found.push((call.node, name.clone(), format!("{name}({})", args.join(", "))));
    }
    for (node, name, rewrite) in found {
        cx.report(node, format!("`{name}` can be called directly"))
            .fix(Applicability::Safe, "call it directly", vec![replace(node, rewrite)])
            .emit();
    }
}
