use tx0_php::kind::*;
use tx0_rule::Context;

rule! {
    /// `throw` in `__destruct`: destructors run when the last reference goes away, which
    /// can be during another exception or at the end of the script, where an exception
    /// from the destructor is fatal or replaces the original one. Log the problem
    /// instead. Throws inside a `try` in the destructor, and in closures, are left alone.
    ThrowInDestructor,
    "throw-in-destructor",
    Recommended,
    Warning,
    ["bug"],
    "an exception is thrown from a destructor",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("__destruct") {
        return;
    }
    let mut found = Vec::new();
    for throw in cx.nodes_of(THROW_EXPR) {
        let owner =
            throw.ancestors().find(|a| crate::syntax::FUNCTIONS.contains(&a.kind()) || a.kind() == TRY_STMT);
        let Some(method) = owner.filter(|o| o.kind() == METHOD_DECL) else { continue };
        if method.child(NAME).is_some_and(|n| n.text().eq_ignore_ascii_case(b"__destruct")) {
            found.push(throw);
        }
    }
    for throw in found {
        cx.report(throw, "this destructor throws an exception")
            .note("an exception from a destructor can be fatal or hide another one")
            .emit();
    }
}
