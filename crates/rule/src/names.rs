//! Nodes of a file by a name, such as calls by the name of the function they call, so that a
//! rule looking for a few names pays only for the nodes that have them.

use tx0_syntax::NodeId;

/// Nodes sorted by a name of each. A pack builds one per file with [`crate::Context::shared`]
/// and gives its rules the lookups below.
#[derive(Debug, Default)]
pub struct NameIndex {
    /// Sorted by name, then node.
    entries: Vec<(Box<[u8]>, NodeId)>,
}

impl NameIndex {
    #[must_use]
    pub fn new<'a>(entries: impl IntoIterator<Item = (&'a [u8], NodeId)>) -> Self {
        let mut entries: Vec<(Box<[u8]>, NodeId)> =
            entries.into_iter().map(|(n, id)| (n.into(), id)).collect();
        entries.sort();
        Self { entries }
    }

    /// The nodes with one of the names, in text order. A name given twice gives its nodes
    /// twice.
    #[must_use]
    pub fn named(&self, names: &[&[u8]]) -> Vec<NodeId> {
        let mut ids: Vec<NodeId> = Vec::new();
        for name in names {
            let start = self.entries.partition_point(|(n, _)| &**n < *name);
            ids.extend(self.entries[start..].iter().take_while(|(n, _)| &**n == *name).map(|(_, id)| *id));
        }
        ids.sort();
        ids
    }

    /// The nodes whose name starts with one of the prefixes, in text order, each once.
    #[must_use]
    pub fn prefixed(&self, prefixes: &[&[u8]]) -> Vec<NodeId> {
        let mut ids: Vec<NodeId> = Vec::new();
        for prefix in prefixes {
            let start = self.entries.partition_point(|(n, _)| &**n < *prefix);
            ids.extend(
                self.entries[start..].iter().take_while(|(n, _)| n.starts_with(prefix)).map(|(_, id)| *id),
            );
        }
        ids.sort();
        ids.dedup();
        ids
    }
}

#[cfg(test)]
mod tests {
    use tx0_syntax::NodeId;

    use super::NameIndex;

    #[test]
    fn nodes_are_found_by_name_and_prefix_in_text_order() {
        let index = NameIndex::new([
            (&b"free"[..], NodeId(7)),
            (b"malloc", NodeId(3)),
            (b"free", NodeId(2)),
            (b"mallocx", NodeId(5)),
        ]);
        assert_eq!(index.named(&[b"free"]), [NodeId(2), NodeId(7)]);
        assert_eq!(index.named(&[b"malloc", b"free"]), [NodeId(2), NodeId(3), NodeId(7)]);
        assert_eq!(index.named(&[b"none"]), []);
        assert_eq!(index.prefixed(&[b"malloc", b"mall"]), [NodeId(3), NodeId(5)]);
    }
}
