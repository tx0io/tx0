use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `serde` documents that `flatten` cannot be combined with `deny_unknown_fields`: the
    /// flattened fields count as unknown for the outer struct, so valid input is rejected.
    SerdeFlattenDeny, "serde-flatten-with-deny-unknown-fields", Default, Warning, ["bug", "serde"],
    "a struct uses `#[serde(flatten)]` together with `deny_unknown_fields`, which `serde` does not support"
}

impl SerdeFlattenDeny {
    fn run(cx: &mut Context<'_>) {
        for item in cx.nodes_of(STRUCT) {
            let denies =
                attrs(item).any(|a| path_text(a) == "serde" && cx.text_of(a).contains("deny_unknown_fields"));
            if !denies {
                continue;
            }
            let Some(fields) = item.child(RECORD_FIELD_LIST) else { continue };
            for field in fields.children().filter(|f| f.kind() == RECORD_FIELD) {
                if attrs(field).any(|a| path_text(a) == "serde" && cx.text_of(a).contains("flatten")) {
                    cx.report(
                        field.child(NAME).unwrap_or(field),
                        "`flatten` does not work with `deny_unknown_fields` on the struct",
                    )
                    .emit();
                }
            }
        }
    }
}
