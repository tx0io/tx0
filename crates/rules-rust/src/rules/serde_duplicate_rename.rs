use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `#[serde(rename = "id")]` on two fields, or a rename that equals another field's name,
    /// makes the serialized form ambiguous: deserializing fails with a duplicate field or
    /// silently fills only one of them.
    SerdeDuplicateRename, "serde-duplicate-name", Default, Warning, ["bug", "serde"],
    "two fields of a struct are renamed by `serde` to the same name, so one of them cannot be read or written"
}

impl SerdeDuplicateRename {
    fn run(cx: &mut Context<'_>) {
        for list in cx.nodes_of(RECORD_FIELD_LIST) {
            let mut seen: Vec<(String, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
            for field in list.children().filter(|c| c.kind() == RECORD_FIELD) {
                let mut name = field
                    .child(NAME)
                    .and_then(tx0_syntax::SyntaxNode::first_token)
                    .map(|t| text(t).trim_start_matches("r#").to_owned());
                let mut skipped = false;
                for attr in attrs(field) {
                    if path_text(attr) == "cfg" {
                        skipped = true;
                    }
                    if path_text(attr) != "serde" {
                        continue;
                    }
                    let inner = cx.text_of(attr);
                    if inner.contains("skip") || inner.contains("flatten") {
                        skipped = true;
                    }
                    if let Some(rest) = inner.split("rename").nth(1) {
                        let rest = rest.trim_start();
                        if let Some(value) = rest.strip_prefix('=') {
                            let value = value.trim_start();
                            if let Some(quoted) = value.strip_prefix('"') {
                                name = quoted.split('"').next().map(str::to_owned);
                            }
                        }
                    }
                }
                let Some(name) = name else { continue };
                if skipped {
                    continue;
                }
                if seen.iter().any(|(n, _)| *n == name) {
                    cx.report(
                        field.child(NAME).unwrap_or(field),
                        format!("another field is also serialized as `{name}`"),
                    )
                    .emit();
                } else {
                    seen.push((name, field));
                }
            }
        }
    }
}
