//! What the rules know about a document: its elements with their names and attributes,
//! where they sit, and the namespaces in scope.

use std::ops::Deref;
use std::rc::Rc;

use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree};
use tx0_xml::kind::{ATTRIBUTE, CDATA, ELEMENT, END_TAG, NAME, SLASH_R_ANGLE, START_TAG, STRING, TEXT};

/// An element and what the rules ask about it.
#[derive(Debug)]
pub struct El {
    pub node: NodeId,
    pub start_tag: NodeId,
    /// The name as written, with its prefix.
    pub name: String,
    pub attrs: Vec<Attr>,
    pub parent: Option<usize>,
    /// Index after the last descendant.
    pub end: usize,
    pub empty: bool,
    pub has_end_tag: bool,
}

/// An attribute as written.
#[derive(Debug)]
pub struct Attr {
    pub node: NodeId,
    pub name: String,
    /// The value without its quotes, references not decoded; `None` when it is missing.
    pub value: Option<String>,
}

impl El {
    #[must_use]
    pub fn attr(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.name == name)
    }

    /// The value of an attribute, trimmed.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&str> {
        self.attr(name).and_then(|a| a.value.as_deref()).map(str::trim)
    }

    /// The name without its prefix.
    #[must_use]
    pub fn local(&self) -> &str {
        self.name.rsplit_once(':').map_or(&self.name, |(_, l)| l)
    }

    /// The prefix of the name, if any.
    #[must_use]
    pub fn prefix(&self) -> Option<&str> {
        self.name.split_once(':').map(|(p, _)| p)
    }
}

/// The facts of one file.
#[derive(Debug)]
pub struct DocData {
    pub elements: Vec<El>,
}

/// The facts of one file, with its tree.
#[derive(Debug, Clone)]
pub struct Doc<'a> {
    pub tree: &'a SyntaxTree,
    data: Rc<DocData>,
}

impl Deref for Doc<'_> {
    type Target = DocData;

    fn deref(&self) -> &DocData {
        &self.data
    }
}

/// Whether a value is a placeholder filled in at build or run time, such as `${db.pass}`,
/// `@db.pass@`, `$(DbPass)` or `#{secret}`.
#[must_use]
pub fn placeholder(value: &str) -> bool {
    value.contains("${")
        || value.contains("$(")
        || value.contains("#{")
        || value.contains("%(")
        || value.contains("{{")
        || (value.starts_with('@') && value.ends_with('@') && value.len() > 2)
        || (value.starts_with('%') && value.ends_with('%') && value.len() > 2)
}

/// Whether bytes have the shape of an XML name, for entity references.
#[must_use]
pub fn name_like(name: &[u8]) -> bool {
    name.first().is_some_and(|&b| b.is_ascii_alphabetic() || b == b'_' || b == b':' || b >= 0x80)
        && name
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'-' | b'.') || b >= 0x80)
}

/// The label of an element for symbols: its name, with its `id` or `name` attribute.
#[must_use]
pub fn label(element: SyntaxNode<'_>) -> String {
    let Some(tag) = element.child(START_TAG) else { return String::new() };
    let name =
        tag.child_token(NAME).map(|t| String::from_utf8_lossy(t.text()).into_owned()).unwrap_or_default();
    let key = tag.children().filter(|a| a.kind() == ATTRIBUTE).find_map(|a| {
        let attr = a.child_token(NAME)?;
        matches!(attr.text(), b"id" | b"name" | b"android:name").then(|| a.child_token(STRING)).flatten()
    });
    match key {
        Some(value) => format!("{name}[{}]", String::from_utf8_lossy(value.text()).trim_matches(['"', '\''])),
        None => name,
    }
}

impl<'a> Doc<'a> {
    pub fn of(cx: &Context<'a>) -> Doc<'a> {
        Doc { tree: cx.tree(), data: cx.shared(DocData::build) }
    }

    #[must_use]
    pub fn node(&self, element: &El) -> SyntaxNode<'a> {
        self.tree.node(element.node)
    }

    #[must_use]
    pub fn tag(&self, element: &El) -> SyntaxNode<'a> {
        self.tree.node(element.start_tag)
    }

    #[must_use]
    pub fn attr_node(&self, attr: &Attr) -> SyntaxNode<'a> {
        self.tree.node(attr.node)
    }

    /// The root element.
    #[must_use]
    pub fn root(&self) -> Option<&El> {
        self.elements.iter().find(|e| e.parent.is_none())
    }

    /// The elements with a local name, with their indices.
    pub fn named<'s>(&'s self, local: &'s str) -> impl Iterator<Item = (usize, &'s El)> + 's {
        self.elements.iter().enumerate().filter(move |(_, e)| e.local() == local)
    }

    /// The indices of the children of an element.
    pub fn children(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        (index + 1..self.elements[index].end).filter(move |&i| self.elements[i].parent == Some(index))
    }

    /// The first child of an element with a local name.
    #[must_use]
    pub fn child(&self, index: usize, local: &str) -> Option<usize> {
        self.children(index).find(|&c| self.elements[c].local() == local)
    }

    /// The indices of the elements around an element, innermost first.
    pub fn ancestors(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.elements[index].parent, |&i| self.elements[i].parent)
    }

    /// The text directly and indirectly inside an element, trimmed.
    #[must_use]
    pub fn text(&self, index: usize) -> String {
        let mut out = String::new();
        for token in self.node(&self.elements[index]).tokens() {
            if token.kind() == TEXT || token.kind() == CDATA {
                let text = String::from_utf8_lossy(token.text());
                out.push_str(
                    text.strip_prefix("<![CDATA[").and_then(|t| t.strip_suffix("]]>")).unwrap_or(&text),
                );
            }
        }
        out.trim().to_owned()
    }

    /// The text of a child element, as `<version>1.0</version>`.
    #[must_use]
    pub fn child_text(&self, index: usize, local: &str) -> Option<String> {
        self.child(index, local).map(|c| self.text(c))
    }

    /// The path of local names from the root to an element, as `project/dependencies`.
    #[must_use]
    pub fn path(&self, index: usize) -> String {
        let mut names: Vec<&str> =
            std::iter::once(index).chain(self.ancestors(index)).map(|i| self.elements[i].local()).collect();
        names.reverse();
        names.join("/")
    }
}

impl DocData {
    fn build(tree: &SyntaxTree) -> Self {
        let mut elements: Vec<El> = Vec::new();
        let mut open: Vec<(usize, u32)> = Vec::new();
        let nodes = tree.nodes();
        for (id, node) in (0u32..).zip(nodes) {
            if node.kind != ELEMENT {
                continue;
            }
            while open.last().is_some_and(|&(_, end)| end <= id) {
                let (index, _) = open.pop().expect("an open element");
                elements[index].end = elements.len();
            }
            let element = tree.node(NodeId(id));
            let Some(start_tag) = element.child(START_TAG) else { continue };
            let name = start_tag
                .child_token(NAME)
                .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                .unwrap_or_default();
            let attrs = start_tag
                .children()
                .filter(|a| a.kind() == ATTRIBUTE)
                .map(|a| Attr {
                    node: a.id(),
                    name: a
                        .child_token(NAME)
                        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                        .unwrap_or_default(),
                    value: a.child_token(STRING).map(|t| {
                        let text = String::from_utf8_lossy(t.text());
                        text.get(1..text.len().saturating_sub(1)).unwrap_or("").to_owned()
                    }),
                })
                .collect();
            let parent = open.last().map(|&(index, _)| index);
            open.push((elements.len(), nodes[id as usize].subtree_end));
            elements.push(El {
                node: element.id(),
                start_tag: start_tag.id(),
                name,
                attrs,
                parent,
                end: 0,
                empty: start_tag.child_token(SLASH_R_ANGLE).is_some(),
                has_end_tag: element.child(END_TAG).is_some(),
            });
        }
        while let Some((index, _)) = open.pop() {
            elements[index].end = elements.len();
        }
        DocData { elements }
    }
}
