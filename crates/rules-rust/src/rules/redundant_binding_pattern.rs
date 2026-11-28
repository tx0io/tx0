use tx0_rule::Context;
use tx0_rust::kind::*;

declare! {
    /// `x @ _` matches everything and binds it to `x`, which is what the pattern `x` does.
    RedundantBindingPattern, "binding-to-wildcard", Strict, Warning, ["style"],
    "a pattern `name @ _` binds a name to a wildcard, which a plain name does"
}

impl RedundantBindingPattern {
    fn run(cx: &mut Context<'_>) {
        for pattern in cx.nodes_of(IDENT_PAT) {
            if pattern.child_token(AT).is_some()
                && pattern.children().last().is_some_and(|c| c.kind() == WILDCARD_PAT)
            {
                cx.report(pattern, "`@ _` adds nothing to the binding").emit();
            }
        }
    }
}
