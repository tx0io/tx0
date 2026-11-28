use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::variable_name;

rule! {
    /// `static function () { return $this->id; }`: a static closure or arrow function is
    /// never bound to an object, so `$this` in it is an `Error` when it runs. Drop
    /// `static`, or pass the object in.
    ThisInStaticClosure,
    "this-in-static-closure",
    Default,
    Error,
    ["bug"],
    "`$this` is used in a static closure",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("static f") {
        return;
    }
    let mut found = Vec::new();
    for var in cx.nodes_of(VARIABLE) {
        if variable_name(var) != Some("this") {
            continue;
        }
        // The innermost closure that binds `$this`: arrow functions take it from around them.
        let owner = var.ancestors().find(|a| {
            matches!(a.kind(), CLOSURE | METHOD_DECL | FUNCTION_DECL | ANON_CLASS)
                || a.kind() == ARROW_FN && a.child_tokens().any(|t| t.kind() == STATIC_KW)
        });
        let Some(owner) = owner.filter(|o| matches!(o.kind(), CLOSURE | ARROW_FN)) else { continue };
        if owner.child_tokens().any(|t| t.kind() == STATIC_KW) {
            found.push(var);
        }
    }
    for var in found {
        cx.report(var, "`$this` is used in a static closure")
            .note("a static closure has no object; remove `static` or pass the object in")
            .emit();
    }
}
