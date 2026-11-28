use tx0_php::kind::VARIABLE;
use tx0_rule::Context;

use crate::syntax::variable_name;

rule! {
    /// `$GLOBALS['config']`: reading and writing global variables through the array hides
    /// the dependency inside the function, and any code anywhere can change the value.
    /// Pass the value in, or keep it in an object that is passed around.
    GlobalsArrayAccess,
    "globals-array-access",
    Strict,
    Note,
    ["maintainability"],
    "global variables are used through `$GLOBALS`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("$GLOBALS") {
        return;
    }
    let found: Vec<_> = cx.nodes_of(VARIABLE).filter(|v| variable_name(*v) == Some("GLOBALS")).collect();
    for node in found {
        cx.report(node, "`$GLOBALS` reaches global variables from anywhere").emit();
    }
}
