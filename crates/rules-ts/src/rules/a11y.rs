//! HTML elements written in JSX and the facts of WAI-ARIA 1.2 that the accessibility rules
//! check them against: roles, states and properties, and which elements a keyboard reaches.

use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode};
use tx0_ts::kind::{
    JSX_ELEMENT, JSX_EXPRESSION, JSX_OPENING_ELEMENT, JSX_SELF_CLOSING_ELEMENT, JSX_SPREAD_ATTRIBUTE,
    JSX_TEXT, STRING,
};

use crate::jsx;
use crate::syntax::{Constant, constant, recovered, unparen};

/// The value of a JSX attribute, as far as it is known without running the code.
#[derive(Clone, Debug)]
pub(super) enum Value<'a> {
    /// The attribute without a value, as `disabled`, which is `true`.
    Bare,
    /// A string, written in quotes or as a literal in braces.
    Text(String),
    /// A number, boolean or `null` literal in braces.
    Literal(Constant),
    /// Any other expression.
    Expr(SyntaxNode<'a>),
}

impl Value<'_> {
    /// The value as text when it is a literal, as the attribute would render it.
    pub(super) fn text(&self) -> Option<String> {
        match self {
            Value::Bare => Some("true".to_owned()),
            Value::Text(s) => Some(s.clone()),
            Value::Literal(Constant::Bool(b)) => Some(b.to_string()),
            Value::Literal(Constant::Number(n)) => Some(format!("{n}")),
            Value::Literal(_) | Value::Expr(_) => None,
        }
    }
}

/// An element whose name starts with a lower-case letter, which React renders as the HTML
/// or SVG element of that name.
#[derive(Clone, Debug)]
pub(super) struct Tag<'a> {
    /// The element, `JSX_ELEMENT` or `JSX_SELF_CLOSING_ELEMENT`.
    pub(super) element: SyntaxNode<'a>,
    /// The opening tag, or the element when it closes itself.
    pub(super) opening: SyntaxNode<'a>,
    pub(super) name: String,
    attributes: Vec<SyntaxNode<'a>>,
    /// Whether the element spreads attributes, which may set any of them.
    pub(super) spread: bool,
}

impl<'a> Tag<'a> {
    /// The attribute with the given name.
    pub(super) fn attribute(&self, name: &str) -> Option<SyntaxNode<'a>> {
        // The names asked for have no namespace, so comparing the first token is enough and
        // allocates nothing.
        self.attributes.iter().copied().find(|a| {
            a.kind() == tx0_ts::kind::JSX_ATTRIBUTE
                && a.first_child().is_none_or(|c| c.kind() != tx0_ts::kind::JSX_NAMESPACED_NAME)
                && a.first_token().is_some_and(|t| t.text() == name.as_bytes())
        })
    }

    pub(super) fn has(&self, name: &str) -> bool {
        self.attribute(name).is_some()
    }

    /// The value of an attribute, if the element has it.
    pub(super) fn value(&self, name: &str) -> Option<Value<'a>> {
        self.attribute(name).map(value)
    }

    /// The value of an attribute as literal text, if it is one.
    pub(super) fn text(&self, name: &str) -> Option<String> {
        self.value(name).and_then(|v| v.text())
    }

    pub(super) fn attributes(&self) -> &[SyntaxNode<'a>] {
        &self.attributes
    }

    /// The roles of the `role` attribute when it is a literal: a list of tokens, of which
    /// browsers use the first they know.
    pub(super) fn roles(&self) -> Vec<String> {
        self.text("role")
            .map(|r| r.split_ascii_whitespace().map(str::to_ascii_lowercase).collect())
            .unwrap_or_default()
    }

    /// The first role of the `role` attribute.
    pub(super) fn role(&self) -> Option<String> {
        self.roles().into_iter().next()
    }

    /// Whether an attribute is present with a value that is not the literal `false`,
    /// `null` or `undefined`.
    pub(super) fn set(&self, name: &str) -> bool {
        match self.value(name) {
            None | Some(Value::Literal(Constant::Bool(false) | Constant::Null)) => false,
            Some(Value::Expr(e)) => !(e.kind() == tx0_ts::kind::NAME_REF && e.text() == b"undefined"),
            Some(_) => true,
        }
    }

    /// Whether a keyboard can reach the element on its own: a link with `href`, a form
    /// control other than a hidden input, a `<summary>`, a media element with controls, or
    /// any element with `tabIndex` or `contentEditable`.
    pub(super) fn focusable(&self) -> bool {
        if self.has("tabIndex") || self.set("contentEditable") {
            return true;
        }
        match self.name.as_str() {
            "a" | "area" => self.has("href"),
            "button" | "select" | "textarea" | "summary" | "iframe" | "embed" => true,
            "input" => self.text("type").is_none_or(|t| !t.eq_ignore_ascii_case("hidden")),
            "audio" | "video" => self.has("controls"),
            _ => false,
        }
    }

    /// Whether the element is a control by its HTML semantics.
    pub(super) fn interactive_element(&self) -> bool {
        match self.name.as_str() {
            "a" | "area" => self.has("href"),
            "button" | "select" | "textarea" | "summary" | "option" | "details" | "datalist" => true,
            "input" => self.text("type").is_none_or(|t| !t.eq_ignore_ascii_case("hidden")),
            "audio" | "video" => self.has("controls"),
            _ => false,
        }
    }

    /// The text and elements between the tags.
    pub(super) fn children(&self) -> Vec<SyntaxNode<'a>> {
        jsx::children(self.element)
    }

    /// Whether the element has content between its tags that is not only whitespace.
    pub(super) fn has_content(&self) -> bool {
        let text =
            jsx::text_tokens(self.element).iter().any(|t| t.text().iter().any(|b| !b.is_ascii_whitespace()));
        text || self.children().iter().any(|c| c.kind() != JSX_TEXT && !empty_expression(*c))
    }

    /// Whether the element has a handler for one of the events.
    pub(super) fn handles(&self, events: &[&str]) -> bool {
        events.iter().any(|e| self.has(e))
    }
}

/// Whether a child is `{}` or `{/* comment */}`, which renders nothing.
fn empty_expression(node: SyntaxNode<'_>) -> bool {
    node.kind() == JSX_EXPRESSION && node.first_child().is_none()
}

/// The value of an attribute node.
pub(super) fn value(attribute: SyntaxNode<'_>) -> Value<'_> {
    if let Some(token) = attribute.child_tokens().find(|t| t.kind() == STRING) {
        let text = String::from_utf8_lossy(token.text());
        return Value::Text(text.get(1..text.len().saturating_sub(1)).unwrap_or("").to_owned());
    }
    let Some(expr) = attribute.child(JSX_EXPRESSION).and_then(SyntaxNode::first_child) else {
        return match attribute.children().last() {
            Some(node) if node.kind() != tx0_ts::kind::JSX_NAMESPACED_NAME => Value::Expr(node),
            _ => Value::Bare,
        };
    };
    let expr = unparen(expr);
    match constant(expr) {
        Some(Constant::String(s)) => Value::Text(s),
        Some(c) => Value::Literal(c),
        None => Value::Expr(expr),
    }
}

/// The HTML and SVG elements of the file, in text order, without those the parser had to
/// recover around. They are found once per file and shared by the rules.
pub(super) fn tags<'a>(cx: &Context<'a>) -> Vec<Tag<'a>> {
    if cx.nodes_of(JSX_OPENING_ELEMENT).next().is_none()
        && cx.nodes_of(JSX_SELF_CLOSING_ELEMENT).next().is_none()
    {
        return Vec::new();
    }
    let found = cx.shared(|_| find(cx));
    let tree = cx.tree();
    found
        .iter()
        .map(|(element, opening, name, attributes, spread)| Tag {
            element: tree.node(*element),
            opening: tree.node(*opening),
            name: name.clone(),
            attributes: attributes.iter().map(|a| tree.node(*a)).collect(),
            spread: *spread,
        })
        .collect()
}

/// An element as ids: the element, its opening tag, its name, its attributes and whether
/// it spreads attributes.
type Found = (NodeId, NodeId, String, Vec<NodeId>, bool);

fn find(cx: &Context<'_>) -> Vec<Found> {
    let mut out: Vec<Found> = cx
        .nodes_of(JSX_OPENING_ELEMENT)
        .chain(cx.nodes_of(JSX_SELF_CLOSING_ELEMENT))
        .filter_map(|opening| {
            let element = if opening.kind() == JSX_OPENING_ELEMENT { opening.parent()? } else { opening };
            if element.kind() != JSX_ELEMENT && element.kind() != JSX_SELF_CLOSING_ELEMENT {
                return None;
            }
            let name = jsx::tag_name(element)?;
            if !name.starts_with(|c: char| c.is_ascii_lowercase())
                || name.contains(['.', ':', '-'])
                || recovered(element)
            {
                return None;
            }
            let attributes = jsx::attributes(element);
            let spread = attributes.iter().any(|a| a.kind() == JSX_SPREAD_ATTRIBUTE);
            Some((element.id(), opening.id(), name, attributes.iter().map(|a| a.id()).collect(), spread))
        })
        .collect();
    out.sort_by_key(|t| t.0.0);
    out
}

/// The roles of WAI-ARIA 1.2 that elements may take, with those of the digital publishing
/// and graphics modules, which start with `doc-` and `graphics-`.
const ROLES: &[&str] = &[
    "alert",
    "alertdialog",
    "application",
    "article",
    "banner",
    "blockquote",
    "button",
    "caption",
    "cell",
    "checkbox",
    "code",
    "columnheader",
    "combobox",
    "comment",
    "complementary",
    "contentinfo",
    "definition",
    "deletion",
    "dialog",
    "directory",
    "document",
    "emphasis",
    "feed",
    "figure",
    "form",
    "generic",
    "grid",
    "gridcell",
    "group",
    "heading",
    "image",
    "img",
    "insertion",
    "link",
    "list",
    "listbox",
    "listitem",
    "log",
    "main",
    "mark",
    "marquee",
    "math",
    "menu",
    "menubar",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "meter",
    "navigation",
    "none",
    "note",
    "option",
    "paragraph",
    "presentation",
    "progressbar",
    "radio",
    "radiogroup",
    "region",
    "row",
    "rowgroup",
    "rowheader",
    "scrollbar",
    "search",
    "searchbox",
    "sectionfooter",
    "sectionheader",
    "separator",
    "slider",
    "spinbutton",
    "status",
    "strong",
    "subscript",
    "suggestion",
    "superscript",
    "switch",
    "tab",
    "table",
    "tablist",
    "tabpanel",
    "term",
    "textbox",
    "time",
    "timer",
    "toolbar",
    "tooltip",
    "tree",
    "treegrid",
    "treeitem",
];

/// The roles that only organize the taxonomy of WAI-ARIA and must not be used in content.
pub(super) const ABSTRACT_ROLES: &[&str] = &[
    "command",
    "composite",
    "input",
    "landmark",
    "range",
    "roletype",
    "section",
    "sectionhead",
    "select",
    "structure",
    "widget",
    "window",
];

/// Whether a role is defined for use in content.
pub(super) fn known_role(role: &str) -> bool {
    ROLES.contains(&role) || role.starts_with("doc-") || role.starts_with("graphics-")
}

/// The roles of widgets, which users operate.
pub(super) const INTERACTIVE_ROLES: &[&str] = &[
    "button",
    "checkbox",
    "combobox",
    "grid",
    "gridcell",
    "link",
    "listbox",
    "menu",
    "menubar",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "radio",
    "radiogroup",
    "scrollbar",
    "searchbox",
    "slider",
    "spinbutton",
    "switch",
    "tab",
    "tablist",
    "textbox",
    "toolbar",
    "tree",
    "treegrid",
    "treeitem",
];

/// Roles of content that users read rather than operate.
pub(super) const CONTENT_ROLES: &[&str] = &[
    "article",
    "banner",
    "blockquote",
    "caption",
    "cell",
    "code",
    "complementary",
    "contentinfo",
    "definition",
    "deletion",
    "document",
    "emphasis",
    "feed",
    "figure",
    "heading",
    "img",
    "insertion",
    "list",
    "listitem",
    "main",
    "math",
    "meter",
    "navigation",
    "note",
    "paragraph",
    "presentation",
    "none",
    "region",
    "rowgroup",
    "strong",
    "subscript",
    "superscript",
    "table",
    "term",
    "time",
    "tooltip",
    "status",
    "log",
    "marquee",
    "timer",
    "alert",
    "progressbar",
];

/// Elements that show content and have a meaning of their own, but take no input.
pub(super) const CONTENT_ELEMENTS: &[&str] = &[
    "article",
    "aside",
    "blockquote",
    "caption",
    "dd",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "img",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "ul",
    "address",
    "fieldset",
    "legend",
    "time",
    "meter",
    "progress",
    "output",
    "code",
    "em",
    "strong",
    "abbr",
    "cite",
    "q",
    "dfn",
    "mark",
    "small",
    "sub",
    "sup",
];

/// Events that users trigger by pointing or typing, which make an element act as a control.
pub(super) const INTERACTIVE_HANDLERS: &[&str] =
    &["onClick", "onMouseDown", "onMouseUp", "onKeyDown", "onKeyUp", "onKeyPress"];

/// The kind of value a state or property of WAI-ARIA 1.2 takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AriaType {
    /// `true` or `false`.
    Boolean,
    /// `true`, `false` or `undefined`.
    OptionalBoolean,
    /// `true`, `false` or `mixed`.
    Tristate,
    Integer,
    Number,
    /// One of the listed tokens.
    Token(&'static [&'static str]),
    /// A list of the listed tokens, separated by spaces.
    Tokens(&'static [&'static str]),
    /// A string, an id or a list of ids.
    Text,
}

/// The states and properties of WAI-ARIA 1.2 and the values they take.
pub(super) fn aria_type(name: &str) -> Option<AriaType> {
    use AriaType::{Boolean, Integer, Number, OptionalBoolean, Text, Token, Tokens, Tristate};
    Some(match name {
        "aria-atomic"
        | "aria-busy"
        | "aria-disabled"
        | "aria-modal"
        | "aria-multiline"
        | "aria-multiselectable"
        | "aria-readonly"
        | "aria-required" => Boolean,
        "aria-expanded" | "aria-selected" | "aria-hidden" | "aria-grabbed" => OptionalBoolean,
        "aria-checked" | "aria-pressed" => Tristate,
        "aria-colcount" | "aria-colindex" | "aria-colspan" | "aria-level" | "aria-posinset"
        | "aria-rowcount" | "aria-rowindex" | "aria-rowspan" | "aria-setsize" => Integer,
        "aria-valuemax" | "aria-valuemin" | "aria-valuenow" => Number,
        "aria-autocomplete" => Token(&["inline", "list", "both", "none"]),
        "aria-current" => Token(&["page", "step", "location", "date", "time", "true", "false"]),
        "aria-haspopup" => Token(&["false", "true", "menu", "listbox", "tree", "grid", "dialog"]),
        "aria-invalid" => Token(&["grammar", "false", "spelling", "true"]),
        "aria-live" => Token(&["assertive", "off", "polite"]),
        "aria-orientation" => Token(&["horizontal", "undefined", "vertical"]),
        "aria-sort" => Token(&["ascending", "descending", "none", "other"]),
        "aria-relevant" => Tokens(&["additions", "all", "removals", "text"]),
        "aria-dropeffect" => Tokens(&["copy", "execute", "link", "move", "none", "popup"]),
        "aria-activedescendant"
        | "aria-controls"
        | "aria-describedby"
        | "aria-description"
        | "aria-details"
        | "aria-errormessage"
        | "aria-flowto"
        | "aria-keyshortcuts"
        | "aria-label"
        | "aria-labelledby"
        | "aria-owns"
        | "aria-placeholder"
        | "aria-roledescription"
        | "aria-valuetext"
        | "aria-braillelabel"
        | "aria-brailleroledescription"
        | "aria-colindextext"
        | "aria-rowindextext" => Text,
        _ => return None,
    })
}

/// The role an element has without a `role` attribute, where HTML gives it one that does
/// not depend on the element's context or name.
pub(super) fn implicit_role(tag: &Tag<'_>) -> Option<&'static str> {
    Some(match tag.name.as_str() {
        "button" => "button",
        "a" | "area" if tag.has("href") => "link",
        "nav" => "navigation",
        "main" => "main",
        "aside" => "complementary",
        "article" => "article",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading",
        "table" => "table",
        "tr" => "row",
        "tbody" | "thead" | "tfoot" => "rowgroup",
        "textarea" => "textbox",
        "dialog" => "dialog",
        "hr" => "separator",
        "progress" => "progressbar",
        "option" => "option",
        "fieldset" => "group",
        "figure" => "figure",
        "output" => "status",
        "dd" => "definition",
        "dt" => "term",
        "p" => "paragraph",
        "blockquote" => "blockquote",
        "meter" => "meter",
        "search" => "search",
        "input" => match tag.text("type")?.to_ascii_lowercase().as_str() {
            "checkbox" => "checkbox",
            "radio" => "radio",
            "button" | "submit" | "reset" | "image" => "button",
            "range" => "slider",
            "number" => "spinbutton",
            _ => return None,
        },
        _ => return None,
    })
}
