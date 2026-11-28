use tx0_rule::Context;
use tx0_rust::kind::*;

declare! {
    /// In `Kind::A | _ =>` the `_` matches every value, so the other alternatives add nothing and
    /// suggest a distinction that does not exist.
    WildcardInOrPattern, "wildcard-in-or-pattern", Recommended, Warning, ["smell"],
    "a `|` pattern lists alternatives next to `_`, which matches everything anyway"
}

impl WildcardInOrPattern {
    fn run(cx: &mut Context<'_>) {
        for pattern in cx.nodes_of(OR_PAT) {
            if pattern.children().any(|c| c.kind() == WILDCARD_PAT) {
                cx.report(pattern, "`_` already matches everything the other alternatives match").emit();
            }
        }
    }
}
