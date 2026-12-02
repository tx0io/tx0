use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::variable_name;

rule! {
    /// `catch (NotFound $e) { return null; }` with `$e` unused: since PHP 8.0 the variable
    /// can be left out, `catch (NotFound)`, which says that the exception itself does not
    /// matter. For code that runs on PHP 8.
    ///
    /// Reported only where `composer.json` requires PHP 8.0 or later.
    UnusedCatchVariable,
    "unused-catch-variable",
    All,
    Note,
    ["style"],
    "the variable of a `catch` is never used",
    php: (8, 0),
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("catch") {
        return;
    }
    let mut found = Vec::new();
    for clause in cx.nodes_of(CATCH_CLAUSE) {
        let Some(var) = clause.child(VARIABLE) else { continue };
        let Some(name) = variable_name(var) else { continue };
        let Some(body) = clause.child(BLOCK) else { continue };
        let used = body
            .descendants()
            .any(|d| variable_name(d) == Some(name) || matches!(d.kind(), VARIABLE_VARIABLE | INCLUDE_EXPR))
            || String::from_utf8_lossy(body.text()).contains("get_defined_vars")
            || String::from_utf8_lossy(body.text()).contains("compact");
        if !used {
            found.push((var, name.to_owned()));
        }
    }
    for (var, name) in found {
        cx.report(var, format!("`${name}` is never used"))
            .note("leave the variable out: `catch (Type)`")
            .emit();
    }
}
