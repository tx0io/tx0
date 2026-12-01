//! What the rules know about a document: its elements with lowercase names, their
//! attributes, where they sit, and the ids the document defines.
//!
//! The facts are built once per file from the syntax tree and shared by all rules through
//! [`Doc::of`].

use std::collections::BTreeMap;
use std::ops::Deref;
use std::rc::Rc;

use tx0_html::kind::{
    ATTR_NAME, ATTR_VALUE, ATTRIBUTE, CDATA, ELEMENT, END_TAG, EQ, RAW_TEXT, SLASH_R_ANGLE, START_TAG,
    TAG_NAME, TEXT,
};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree};

/// An element and what the rules ask about it.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools, reason = "independent facts about one element")]
pub struct El {
    pub node: NodeId,
    pub start_tag: NodeId,
    /// The lowercase tag name.
    pub name: String,
    pub attrs: Vec<Attr>,
    /// Index of the parent element in [`DocData::elements`].
    pub parent: Option<usize>,
    /// Index after the last descendant: the descendants are `index + 1..end`.
    pub end: usize,
    /// Inside `svg` or `math`, or one of them.
    pub foreign: bool,
    /// Inside a `template` element, whose content is not part of the page until a script
    /// uses it.
    pub in_template: bool,
    /// The start tag holds template code in place of attributes, such as `{% if x %}` or
    /// `{{ attrs }}`, or spreads attributes from an object, so attributes may be present
    /// that the markup does not show.
    pub templated: bool,
    pub self_closed: bool,
    pub has_end_tag: bool,
}

/// An attribute as written.
#[derive(Debug)]
pub struct Attr {
    pub node: NodeId,
    /// The lowercase name.
    pub name: String,
    /// The name as written.
    pub raw_name: String,
    /// The value without its quotes, as written; `None` for an attribute without `=`.
    pub value: Option<String>,
}

impl Attr {
    /// The value when it is literal text, not template code, without character
    /// references decoded. An attribute without a value has the empty string.
    #[must_use]
    pub fn literal(&self) -> Option<&str> {
        let value = self.value.as_deref().unwrap_or("");
        (!has_template_code(value)).then_some(value)
    }

    /// The literal value with character references decoded.
    #[must_use]
    pub fn decoded(&self) -> Option<String> {
        self.literal().map(decode)
    }
}

impl El {
    #[must_use]
    pub fn attr(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.name == name)
    }

    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.attr(name).is_some()
    }

    /// The literal value of an attribute, trimmed.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&str> {
        self.attr(name).and_then(Attr::literal).map(str::trim)
    }

    /// The literal value of an attribute, decoded, trimmed and in lowercase.
    #[must_use]
    pub fn lower(&self, name: &str) -> Option<String> {
        self.attr(name).and_then(Attr::decoded).map(|v| v.trim().to_ascii_lowercase())
    }

    /// Whether an attribute is written or bound by a template: `alt`, `:alt`,
    /// `v-bind:alt`, `[alt]`, `[attr.alt]`, `bind-alt`, `x-bind:alt`, `th:alt`,
    /// `ng-alt`, `alt.bind`, and so on.
    #[must_use]
    pub fn bound(&self, name: &str) -> bool {
        self.attrs.iter().any(|a| binds(&a.name, name))
    }

    /// Whether the attribute is set to template code or bound, so that its value is not
    /// known from the markup.
    #[must_use]
    pub fn dynamic(&self, name: &str) -> bool {
        self.attrs.iter().any(|a| a.name != name && binds(&a.name, name))
            || self.attr(name).is_some_and(|a| a.literal().is_none())
    }

    /// Whether an element may hold attributes that the markup does not show, or its
    /// attribute `name` is bound.
    #[must_use]
    pub fn unknown(&self, name: &str) -> bool {
        self.templated || self.dynamic(name)
    }

    /// Whether the element is a heading, `h1` to `h6`.
    #[must_use]
    pub fn heading_level(&self) -> Option<u8> {
        match self.name.as_bytes() {
            [b'h', level @ b'1'..=b'6'] => Some(level - b'0'),
            _ => None,
        }
    }

    /// The literal `type` of an `input`, lowercase, with `text` when it has none.
    #[must_use]
    pub fn input_type(&self) -> Option<String> {
        if self.unknown("type") {
            return None;
        }
        Some(self.lower("type").filter(|t| !t.is_empty()).unwrap_or_else(|| "text".to_owned()))
    }
}

/// Whether the attribute named `written` (lowercase) sets or binds the attribute `name`.
fn binds(written: &str, name: &str) -> bool {
    if written == name || written == "th:attr" || written == "th:attrappend" {
        return true;
    }
    let bare = written
        .strip_prefix("v-bind:")
        .or_else(|| written.strip_prefix("x-bind:"))
        .or_else(|| written.strip_prefix(':'))
        .or_else(|| written.strip_prefix("bind-"))
        .or_else(|| written.strip_prefix("th:"))
        .or_else(|| written.strip_prefix("data-th-"))
        .or_else(|| written.strip_prefix("ng-attr-"))
        .or_else(|| written.strip_prefix("ng-"))
        .or_else(|| written.strip_prefix("[attr.").and_then(|w| w.strip_suffix(']')))
        .or_else(|| written.strip_prefix("[(").and_then(|w| w.strip_suffix(")]")))
        .or_else(|| written.strip_prefix('[').and_then(|w| w.strip_suffix(']')))
        .or_else(|| written.split_once('.').map(|(n, _)| n))
        .unwrap_or("");
    bare == name
}

/// The facts of one file, with the tree they were read from.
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

/// The facts of one file.
#[derive(Debug)]
pub struct DocData {
    /// All elements in the order their start tags appear.
    pub elements: Vec<El>,
    /// The file is a whole page, with an `html` element, rather than a part of one.
    pub whole: bool,
    /// The file holds template code somewhere, such as `{{ }}`, `{% %}` or `<% %>`.
    pub templated: bool,
    /// Literal ids outside `template` elements, with the elements that have them.
    pub ids: BTreeMap<String, Vec<usize>>,
}

/// Thymeleaf attributes that put a fragment in place of the element or of its content, so
/// that what the markup shows is not what the page gets.
const REPLACED: [&str; 9] = [
    "th:replace",
    "th:insert",
    "th:include",
    "th:substituteby",
    "data-th-replace",
    "data-th-insert",
    "data-th-include",
    "layout:decorate",
    "layout:decorator",
];

/// Markers of template languages: Mustache, Handlebars, Jinja, Liquid, Twig, Go templates,
/// ERB, EJS, JSP, ASP, PHP, Razor, server side includes and JavaScript template literals.
const TEMPLATE_MARKERS: &[&str] =
    &["{{", "{%", "<%", "<?", "${", "[[", "{#", "@{", "@(", "#{", "{$", "<!--#"];

/// Whether text holds template code.
#[must_use]
pub fn has_template_code(text: &str) -> bool {
    TEMPLATE_MARKERS.iter().any(|m| text.contains(m))
}

/// The text of an attribute value without its quotes.
#[must_use]
pub fn unquote(value: &str) -> &str {
    let bytes = value.as_bytes();
    match bytes.first() {
        Some(&q @ (b'"' | b'\'')) => {
            let inner = &value[1..];
            if inner.as_bytes().last() == Some(&q) { &inner[..inner.len() - 1] } else { inner }
        }
        _ => value,
    }
}

/// Decodes the character references of text: numeric ones and the named ones that
/// matter for comparisons. Unknown names stay as written.
#[must_use]
pub fn decode(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '#')).map(|e| e + 1);
        let decoded = match end {
            Some(e) if rest[e..].starts_with(';') => reference(&rest[1..e]).map(|c| (c, e + 1)),
            _ => None,
        };
        let (c, len) = decoded.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[len..];
    }
    out.push_str(rest);
    out
}

/// The character of a reference, given without `&` and `;`.
fn reference(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let value = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => number.parse().ok(),
        };
        return value.and_then(char::from_u32);
    }
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some('\u{a0}'),
        _ => None,
    }
}

impl<'a> Doc<'a> {
    /// The facts of the file being checked, built by the first rule that asks.
    pub fn of(cx: &Context<'a>) -> Doc<'a> {
        Doc { tree: cx.tree(), data: cx.shared(DocData::build) }
    }

    /// The node of an element.
    #[must_use]
    pub fn node(&self, element: &El) -> SyntaxNode<'a> {
        self.tree.node(element.node)
    }

    /// The start tag of an element.
    #[must_use]
    pub fn tag(&self, element: &El) -> SyntaxNode<'a> {
        self.tree.node(element.start_tag)
    }

    /// The node of an attribute.
    #[must_use]
    pub fn attr_node(&self, attr: &Attr) -> SyntaxNode<'a> {
        self.tree.node(attr.node)
    }

    /// The name of an element as written in the source, for messages.
    #[must_use]
    pub fn written_name(&self, element: &El) -> String {
        self.tag(element)
            .child_token(TAG_NAME)
            .map(|t| String::from_utf8_lossy(t.text()).into_owned())
            .unwrap_or_default()
    }

    /// The elements of a name, with their indices.
    pub fn named<'s>(&'s self, name: &'s str) -> impl Iterator<Item = (usize, &'s El)> + 's {
        self.elements.iter().enumerate().filter(move |(_, e)| e.name == name)
    }

    /// The indices of the children of an element.
    pub fn children(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        (index + 1..self.elements[index].end).filter(move |&i| self.elements[i].parent == Some(index))
    }

    /// The indices of the elements around an element, innermost first.
    pub fn ancestors(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.elements[index].parent, |&i| self.elements[i].parent)
    }

    /// The text inside an element, with character references decoded and whitespace
    /// collapsed, as a reader sees it, without the content of `script`, `style` and
    /// `template`.
    #[must_use]
    pub fn text(&self, index: usize) -> String {
        let element = &self.elements[index];
        let mut out = String::new();
        let mut skip_until = 0u32;
        for token in self.node(element).tokens() {
            if token.id().0 < skip_until {
                continue;
            }
            let kind = token.kind();
            if kind == TEXT || kind == CDATA {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(&decode(&String::from_utf8_lossy(token.text())));
            } else if kind == RAW_TEXT {
                let raw_name = self
                    .node(element)
                    .token_parent(token.id())
                    .unwrap_or_else(|| self.node(element))
                    .child(START_TAG)
                    .and_then(|t| t.child_token(TAG_NAME))
                    .map(|t| t.text().to_ascii_lowercase());
                if matches!(raw_name.as_deref(), Some(b"title" | b"textarea" | b"xmp")) {
                    out.push(' ');
                    out.push_str(&decode(&String::from_utf8_lossy(token.text())));
                }
            } else if kind == TAG_NAME && token.text().eq_ignore_ascii_case(b"template") {
                let template = self.node(element).token_parent(token.id()).and_then(SyntaxNode::parent);
                if let Some(template) = template.filter(|p| p.kind() == ELEMENT && p.id() != element.node) {
                    skip_until = template.token_ids().end;
                }
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The name an element gives to assistive technology from its content and attributes:
    /// its text, the `alt` of images inside, and `aria-label`, `aria-labelledby` and
    /// `title` on it or inside it. Empty when it has none. `None` when part of it is not
    /// known from the markup: bound attributes, template code or elements whose content
    /// comes from elsewhere, such as custom elements and `slot`.
    #[must_use]
    pub fn accessible_name(&self, index: usize) -> Option<String> {
        let mut name = self.text(index);
        for i in std::iter::once(index).chain(index + 1..self.elements[index].end) {
            let element = &self.elements[i];
            if element.templated || element.name.contains('-') || element.name == "slot" {
                return None;
            }
            if ["aria-label", "aria-labelledby", "title", "alt", "value"].iter().any(|a| element.dynamic(a)) {
                return None;
            }
            if i != index && element.lower("aria-hidden").as_deref() == Some("true") {
                continue;
            }
            let attrs: &[&str] = match element.name.as_str() {
                "img" | "area" => &["alt", "aria-label", "aria-labelledby", "title"],
                "input" => &["alt", "value", "aria-label", "aria-labelledby", "title"],
                "svg" => &["aria-label", "aria-labelledby"],
                _ => &["aria-label", "aria-labelledby", "title"],
            };
            for attr in attrs {
                if let Some(value) = element.attr(attr).and_then(Attr::decoded) {
                    name.push(' ');
                    name.push_str(value.trim());
                }
            }
            if element.name == "title" && element.foreign {
                name.push(' ');
                name.push_str(&self.text(i));
            }
        }
        if has_template_code(&name) {
            return None;
        }
        Some(name.trim().to_owned())
    }
}

impl DocData {
    fn build(tree: &SyntaxTree) -> Self {
        let text = std::str::from_utf8(tree.text()).unwrap_or("");
        let mut elements: Vec<El> = Vec::new();
        // Open elements: index in `elements` and the node id where their subtree ends.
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
                .child_token(TAG_NAME)
                .map(|t| String::from_utf8_lossy(t.text()).to_ascii_lowercase())
                .unwrap_or_default();
            let attrs: Vec<Attr> = start_tag
                .children()
                .filter(|a| a.kind() == ATTRIBUTE)
                .map(|a| {
                    let raw_name = a
                        .child_token(ATTR_NAME)
                        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                        .unwrap_or_default();
                    let value = a
                        .child_token(ATTR_VALUE)
                        .map(|t| unquote(&String::from_utf8_lossy(t.text())).to_owned());
                    let value =
                        if a.child_token(EQ).is_some() { Some(value.unwrap_or_default()) } else { value };
                    Attr { node: a.id(), name: raw_name.to_ascii_lowercase(), raw_name, value }
                })
                .collect();
            let parent = open.last().map(|&(index, _)| index);
            let inherited = |f: fn(&El) -> bool| parent.is_some_and(|p| f(&elements[p]));
            let foreign = name == "svg" || name == "math" || inherited(|p| p.foreign);
            let in_template = inherited(|p| p.in_template || p.name == "template");
            let templated = attrs.iter().any(|a| {
                a.raw_name.contains(['{', '}', '%', '<', '$'])
                    || a.raw_name.starts_with("...")
                    || matches!(a.name.as_str(), "v-bind" | "x-bind" | "th:attr" | "v-bind.prop")
                    || REPLACED.contains(&a.name.as_str())
            });
            let self_closed = start_tag.child_token(SLASH_R_ANGLE).is_some();
            let has_end_tag = element.child(END_TAG).is_some();
            open.push((elements.len(), nodes[id as usize].subtree_end));
            elements.push(El {
                node: element.id(),
                start_tag: start_tag.id(),
                name,
                attrs,
                parent,
                end: 0,
                foreign,
                in_template,
                templated,
                self_closed,
                has_end_tag,
            });
        }
        while let Some((index, _)) = open.pop() {
            elements[index].end = elements.len();
        }
        let mut ids: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, element) in elements.iter().enumerate() {
            if element.in_template {
                continue;
            }
            if let Some(id) = element.attr("id").and_then(Attr::literal) {
                ids.entry(id.to_owned()).or_default().push(index);
            }
        }
        let whole = elements.iter().any(|e| e.name == "html");
        DocData { elements, whole, templated: has_template_code(text), ids }
    }
}
