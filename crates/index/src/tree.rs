//! Merkle tree over file contents.
//!
//! Every directory has a fingerprint of its sorted children (name, kind and fingerprint), so
//! equal fingerprints mean equal subtrees. Two trees are compared by descending only into
//! children whose fingerprints differ: a diff costs time proportional to the changes and the
//! depth, not to the size of the repository. The root fingerprint identifies the content of
//! a whole tree, and a directory fingerprint identifies a component, so both serve as cache
//! keys.

use std::cmp::Ordering;

use tx0_fingerprint::{Domain, Fingerprint};

use crate::Index;

static DOMAIN: Domain = Domain::new("tx0 tree v1");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Child {
    File(Fingerprint),
    Dir(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Node {
    fingerprint: Fingerprint,
    children: Vec<(String, Child)>,
}

/// An immutable tree of fingerprints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    nodes: Vec<Node>,
    root: u32,
}

/// Result of [`Tree::diff`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeDiff {
    /// Files that were added, removed or changed, sorted.
    pub paths: Vec<String>,
    /// Directories compared. Equal subtrees are not entered.
    pub visited: usize,
}

impl Tree {
    #[must_use]
    pub fn of_index(index: &Index) -> Self {
        Self::from_sorted(index.entries().iter().map(|e| (e.path.as_str(), e.content)))
    }

    /// Builds a tree from files sorted bytewise by path, as an [`Index`] keeps them.
    ///
    /// # Panics
    ///
    /// If the paths are not sorted and unique, or a name is both a file and a directory.
    #[must_use]
    pub fn from_sorted<'a>(files: impl IntoIterator<Item = (&'a str, Fingerprint)>) -> Self {
        let files: Vec<(&str, Fingerprint)> = files.into_iter().collect();
        assert!(files.windows(2).all(|w| w[0].0 < w[1].0), "paths must be sorted and unique");
        let mut nodes = Vec::new();
        let root = build(&files, &mut nodes);
        Self { nodes, root }
    }

    /// The [`Tree::root`] of the tree [`Tree::from_sorted`] builds from `files`, worked out
    /// without building it: no names are copied and no directories kept.
    ///
    /// # Panics
    ///
    /// As [`Tree::from_sorted`].
    #[must_use]
    pub fn root_of_sorted(files: &[(&str, Fingerprint)]) -> Fingerprint {
        assert!(files.windows(2).all(|w| w[0].0 < w[1].0), "paths must be sorted and unique");
        root_of(files, 0)
    }

    #[must_use]
    pub fn root(&self) -> Fingerprint {
        self.nodes[self.root as usize].fingerprint
    }

    /// Fingerprint of a directory (`""` for the root) or a file.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<Fingerprint> {
        let mut node = self.root;
        if path.is_empty() {
            return Some(self.root());
        }
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            let children = &self.nodes[node as usize].children;
            let i = children.binary_search_by(|(name, _)| name.as_str().cmp(part)).ok()?;
            match children[i].1 {
                Child::Dir(next) => node = next,
                Child::File(fp) => return parts.peek().is_none().then_some(fp),
            }
        }
        Some(self.nodes[node as usize].fingerprint)
    }

    /// Files that differ between `self` and `other`.
    #[must_use]
    pub fn diff(&self, other: &Self) -> TreeDiff {
        let mut out = TreeDiff::default();
        diff_nodes(self, self.root, other, other.root, "", &mut out);
        out.paths.sort_unstable();
        out
    }

    fn files_below(&self, node: u32, prefix: &str, out: &mut Vec<String>) {
        for (name, child) in &self.nodes[node as usize].children {
            match child {
                Child::File(_) => out.push(format!("{prefix}{name}")),
                Child::Dir(next) => self.files_below(*next, &format!("{prefix}{name}/"), out),
            }
        }
    }
}

/// Builds the node for `files`, whose paths are relative to it, and returns its index.
fn build(files: &[(&str, Fingerprint)], nodes: &mut Vec<Node>) -> u32 {
    let mut children = Vec::new();
    let mut i = 0;
    while i < files.len() {
        let (path, fp) = files[i];
        if let Some((dir, _)) = path.split_once('/') {
            // Paths under `dir/` are contiguous in bytewise order.
            let prefix_len = dir.len() + 1;
            let end = i + files[i..]
                .iter()
                .take_while(|(p, _)| p.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/')))
                .count();
            let inner: Vec<(&str, Fingerprint)> =
                files[i..end].iter().map(|(p, f)| (&p[prefix_len..], *f)).collect();
            children.push((dir.to_owned(), Child::Dir(build(&inner, nodes))));
            i = end;
        } else {
            children.push((path.to_owned(), Child::File(fp)));
            i += 1;
        }
    }
    children.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    assert!(children.windows(2).all(|w| w[0].0 != w[1].0), "a name is both a file and a directory");

    let mut hasher = DOMAIN.hasher();
    hasher.write(&children.len());
    for (name, child) in &children {
        match child {
            Child::File(fp) => {
                hasher.write(&0u8);
                hasher.write(name);
                hasher.write(fp);
            }
            Child::Dir(index) => {
                hasher.write(&1u8);
                hasher.write(name);
                hasher.write(&nodes[*index as usize].fingerprint);
            }
        }
    }
    let index = u32::try_from(nodes.len()).expect("fewer than 2^32 directories");
    nodes.push(Node { fingerprint: hasher.finish(), children });
    index
}

/// The fingerprint [`build`] gives the directory of `files`, whose paths all start with the
/// same `skip` bytes, the directory's path and a slash.
fn root_of(files: &[(&str, Fingerprint)], skip: usize) -> Fingerprint {
    let mut children: Vec<(&str, Child, Fingerprint)> = Vec::new();
    let mut i = 0;
    while i < files.len() {
        let (path, fp) = files[i];
        let path = &path[skip..];
        if let Some((dir, _)) = path.split_once('/') {
            let end = i + files[i..]
                .iter()
                .take_while(|(p, _)| p[skip..].strip_prefix(dir).is_some_and(|rest| rest.starts_with('/')))
                .count();
            children.push((dir, Child::Dir(0), root_of(&files[i..end], skip + dir.len() + 1)));
            i = end;
        } else {
            children.push((path, Child::File(fp), fp));
            i += 1;
        }
    }
    children.sort_unstable_by(|a, b| a.0.cmp(b.0));
    assert!(children.windows(2).all(|w| w[0].0 != w[1].0), "a name is both a file and a directory");
    let mut hasher = StableHasher::new(DOMAIN);
    hasher.write(&children.len());
    for (name, child, fp) in &children {
        hasher.write(&u8::from(matches!(child, Child::Dir(_))));
        hasher.write(*name);
        hasher.write(fp);
    }
    hasher.finish()
}

fn diff_nodes(left: &Tree, left_node: u32, right: &Tree, right_node: u32, prefix: &str, out: &mut TreeDiff) {
    let (ours, theirs) = (&left.nodes[left_node as usize], &right.nodes[right_node as usize]);
    if ours.fingerprint == theirs.fingerprint {
        return;
    }
    out.visited += 1;
    let (mut i, mut j) = (0, 0);
    loop {
        let (name, ours_child, theirs_child) = match (ours.children.get(i), theirs.children.get(j)) {
            (None, None) => break,
            (Some(o), None) => (&o.0, Some(o.1), None),
            (None, Some(t)) => (&t.0, None, Some(t.1)),
            (Some(o), Some(t)) => match o.0.cmp(&t.0) {
                Ordering::Less => (&o.0, Some(o.1), None),
                Ordering::Greater => (&t.0, None, Some(t.1)),
                Ordering::Equal => (&o.0, Some(o.1), Some(t.1)),
            },
        };
        i += usize::from(ours_child.is_some());
        j += usize::from(theirs_child.is_some());
        compare_children(left, ours_child, right, theirs_child, &format!("{prefix}{name}"), out);
    }
}

/// Compares the entries named `path` on both sides.
fn compare_children(
    left: &Tree,
    ours: Option<Child>,
    right: &Tree,
    theirs: Option<Child>,
    path: &str,
    out: &mut TreeDiff,
) {
    match (ours, theirs) {
        (Some(Child::File(x)), Some(Child::File(y))) => {
            if x != y {
                out.paths.push(path.to_owned());
            }
        }
        (Some(Child::Dir(x)), Some(Child::Dir(y))) => diff_nodes(left, x, right, y, &format!("{path}/"), out),
        (ours, theirs) => {
            for (side, tree) in [(ours, left), (theirs, right)] {
                match side {
                    Some(Child::File(_)) => out.paths.push(path.to_owned()),
                    Some(Child::Dir(node)) => tree.files_below(node, &format!("{path}/"), &mut out.paths),
                    None => {}
                }
            }
        }
    }
}
