use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// In `Point { x: x, y: y }` each field is initialized from a variable of the same name,
    /// which `Point { x, y }` writes once.
    RedundantFieldNames, "redundant-field-name", Strict, Warning, ["style"],
    "a struct literal writes `name: name` where the shorthand `name` says the same"
}

impl RedundantFieldNames {
    fn run(cx: &mut Context<'_>) {
        for field in cx.nodes_of(RECORD_EXPR_FIELD) {
            let Some(name) =
                field.child(NAME).or_else(|| field.child(PATH)).and_then(tx0_syntax::SyntaxNode::first_token)
            else {
                continue;
            };
            if field.child_token(COLON).is_none() {
                continue;
            }
            let Some(value) = field.children().last() else { continue };
            if simple_name(value) == Some(text(name)) && field.children().count() == 2 {
                let shorthand = text(name).to_owned();
                cx.report(field, format!("`{shorthand}: {shorthand}` can be written `{shorthand}`"))
                    .fix(
                        tx0_diagnostics::Applicability::Safe,
                        "use the shorthand",
                        vec![tx0_rule::replace(field, shorthand)],
                    )
                    .emit();
            }
        }
    }
}
