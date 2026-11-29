//! YAML itself: the keys of a mapping are unique (YAML 1.2, section 3.2.1.1). Parsers that
//! accept a repeated key keep one of the values, most of them the last, so the other is
//! silently lost.

use tx0_config::{Level, Tier};
use tx0_rule::Rule;
use tx0_yaml::kind::{BLOCK_MAPPING, FLOW_MAPPING};

use super::rule;
use crate::syntax::{Documents, Node};

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    vec![Box::new(DuplicateKey::new())]
}

rule!(
    DuplicateKey,
    "yaml:duplicate-key",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A mapping has the same key twice, and one of the values is lost",
    |cx| {
        let path = cx.path();
        // Cirrus CI reads repeated keys of its own files as a list, unlike YAML.
        if path.ends_with(".cirrus.yml") || cx.shared(|tree| Documents::new(tree, path)).templated {
            return;
        }
        for mapping in cx.nodes_of(BLOCK_MAPPING).chain(cx.nodes_of(FLOW_MAPPING)) {
            let mut seen: Vec<(String, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
            for entry in Node(mapping).entries() {
                if entry.key.is_empty() || entry.key == "<<" {
                    continue;
                }
                if let Some((_, first)) = seen.iter().find(|(k, _)| *k == entry.key) {
                    cx.report(
                        entry.key_node(),
                        format!("`{}` is a key of this mapping already; one value is lost", entry.key),
                    )
                    .label(*first, "the first one")
                    .emit();
                } else {
                    seen.push((entry.key.clone(), entry.key_node()));
                }
            }
        }
    }
);
