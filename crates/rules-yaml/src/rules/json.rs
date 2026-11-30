//! JSON: the names in an object should be unique (RFC 8259, section 4). Parsers that accept
//! a repeated name keep one of the values, most of them the last, so the other is silently
//! lost; some reject the file instead.

use std::collections::HashMap;

use tx0_config::{Level, Tier};
use tx0_rule::Rule;
use tx0_yaml::kind::{BLOCK_MAPPING, FLOW_MAPPING};

use super::rule;
use crate::syntax::Node;

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    vec![Box::new(DuplicateKey::new())]
}

rule!(
    DuplicateKey,
    "json:duplicate-key",
    Tier::Recommended,
    Level::Warning,
    &["bug"],
    "An object has the same key twice, and one of the values is lost",
    |cx| {
        // A file with comments or YAML in it is not plain JSON, and a file that does not
        // parse may have its keys out of place. A trailing comma parses as YAML does.
        if !cx.tree().errors().is_empty() || cx.nodes_of(BLOCK_MAPPING).next().is_some() {
            return;
        }
        for object in cx.nodes_of(FLOW_MAPPING) {
            let mut seen: HashMap<String, tx0_syntax::SyntaxNode<'_>> = HashMap::new();
            for entry in Node(object).entries() {
                if let Some(first) = seen.get(&entry.key) {
                    let first = *first;
                    cx.report(
                        entry.key_node(),
                        format!("`{}` is a key of this object already; one value is lost", entry.key),
                    )
                    .label(first, "the first one")
                    .emit();
                } else {
                    seen.insert(entry.key.clone(), entry.key_node());
                }
            }
        }
    }
);
