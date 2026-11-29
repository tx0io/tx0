//! The symbols of findings, as paths of names, and how they are kept for a file.

use std::cell::RefCell;

use tx0_syntax::{FastMap, SyntaxNode};

/// A symbol that is the names of a node and of the nodes around it that have one,
/// outermost first, joined with a separator, such as `Server.ServeHTTP`.
#[derive(Clone, Copy)]
pub struct SymbolPath {
    /// The name a node adds to the path, if any.
    pub name: fn(SyntaxNode<'_>) -> Option<String>,
    pub separator: &'static str,
}

impl SymbolPath {
    /// The symbol around a node.
    #[must_use]
    pub fn of(&self, node: SyntaxNode<'_>) -> String {
        let mut names: Vec<String> =
            std::iter::once(node).chain(node.ancestors()).filter_map(self.name).collect();
        names.reverse();
        names.join(self.separator)
    }
}

impl std::fmt::Debug for SymbolPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SymbolPath").field("separator", &self.separator).finish_non_exhaustive()
    }
}

/// The symbols of the nodes of one tree asked so far, with those of the nodes around them.
/// A node asked for later walks up only to the first node whose symbol is known, so the
/// findings of a long chain, one per level, do not each walk the whole chain. The symbols
/// are those of [`SymbolPath::of`].
#[derive(Default)]
pub(crate) struct Symbols {
    /// The position in `paths` of the symbol of each node known, by node id.
    known: RefCell<FastMap<u32, u32>>,
    /// The distinct symbols, each with whether it has a name at all, as a path that is the
    /// empty string may be one empty name or none.
    paths: RefCell<Vec<(String, bool)>>,
}

impl Symbols {
    pub(crate) fn of(&self, path: &SymbolPath, node: SyntaxNode<'_>) -> String {
        let mut known = self.known.borrow_mut();
        let mut paths = self.paths.borrow_mut();
        // The nodes from this one up to the first whose symbol is known, or to the root.
        let mut below = Vec::new();
        let mut at = Some(node);
        let mut above = None;
        while let Some(n) = at {
            if let Some(&index) = known.get(&n.id().0) {
                above = Some(index);
                break;
            }
            below.push(n);
            at = n.parent();
        }
        let mut current = above;
        for n in below.into_iter().rev() {
            if let Some(name) = (path.name)(n) {
                let symbol = match current.map(|i| &paths[i as usize]) {
                    Some((outer, true)) => format!("{outer}{}{name}", path.separator),
                    _ => name,
                };
                paths.push((symbol, true));
                current = Some(index(paths.len() - 1));
            } else if current.is_none() {
                paths.push((String::new(), false));
                current = Some(index(paths.len() - 1));
            }
            if let Some(index) = current {
                known.insert(n.id().0, index);
            }
        }
        current.map(|i| paths[i as usize].0.clone()).unwrap_or_default()
    }
}

fn index(position: usize) -> u32 {
    u32::try_from(position).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use tx0_go::kind::{BLOCK, FUNC_DECL, IDENT};

    use super::{SymbolPath, Symbols};

    /// Functions by name, and blocks by an empty name, so that empty names are tested too.
    fn name(node: tx0_syntax::SyntaxNode<'_>) -> Option<String> {
        if node.kind() == FUNC_DECL {
            node.child_token(IDENT).map(|t| String::from_utf8_lossy(t.text()).into_owned())
        } else if node.kind() == BLOCK {
            Some(String::new())
        } else {
            None
        }
    }

    #[test]
    fn kept_symbols_are_those_of_the_walk() {
        let text = "package p\n\nfunc f(a int) int {\n\tif a > 0 {\n\t\tg := func() int { return a + 1 }\n\t\treturn g()\n\t}\n\treturn a * 2 + 3\n}\n\nfunc h() {}\n";
        let tree = tx0_go::parse(text.as_bytes());
        let path = SymbolPath { name, separator: "." };
        let nodes: Vec<_> = tree.root().descendants().collect();
        for order in [nodes.clone(), nodes.iter().rev().copied().collect()] {
            let kept = Symbols::default();
            for node in order {
                assert_eq!(kept.of(&path, node), path.of(node), "{:?}", node.kind());
            }
        }
        assert!(nodes.iter().any(|n| path.of(*n) == "f.."));
    }
}
