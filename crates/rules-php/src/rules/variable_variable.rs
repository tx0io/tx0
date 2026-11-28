use tx0_php::kind::VARIABLE_VARIABLE;
use tx0_rule::Context;

rule! {
    /// `$$name = 1`: a variable whose name is computed at run time cannot be found by
    /// searching the code, is invisible to tools, and lets data choose which variable
    /// changes. An array keyed by the name does the same in the open.
    VariableVariable,
    "variable-variable",
    Strict,
    Warning,
    ["maintainability"],
    "a variable is named by the value of another variable",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("$$") && !cx.text().contains("${") {
        return;
    }
    // The outermost of nested ones only: `$$$x` is one finding.
    let found: Vec<_> = cx
        .nodes_of(VARIABLE_VARIABLE)
        .filter(|v| v.parent().is_none_or(|p| p.kind() != VARIABLE_VARIABLE))
        .collect();
    for node in found {
        cx.report(node, "the name of this variable is computed at run time")
            .note("use an array keyed by the name")
            .emit();
    }
}
