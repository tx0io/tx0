//! Reading declarations, values and selectors out of the tree.

use tx0_css::Dialect;
use tx0_css::kind::{
    AT_KEYWORD, AT_RULE, BLOCK, DECLARATION, FLAG, FUNCTION, IDENT, IMPORTANT, INTERPOLATION, PROPERTY, RULE,
    STYLESHEET, VALUE, VARIABLE,
};
use tx0_rule::Context;
use tx0_syntax::{Element, SyntaxNode, SyntaxToken};

/// The dialect of the checked file.
#[must_use]
pub fn dialect(cx: &Context<'_>) -> Dialect {
    match cx.tree().language().name {
        "scss" => Dialect::SCSS,
        "less" => Dialect::LESS,
        _ => Dialect::CSS,
    }
}

/// A declaration with its property, lowercase and without whitespace.
#[derive(Clone, Copy, Debug)]
pub struct Decl<'a> {
    pub node: SyntaxNode<'a>,
    pub property: SyntaxNode<'a>,
    pub value: Option<SyntaxNode<'a>>,
}

impl<'a> Decl<'a> {
    #[must_use]
    pub fn of(node: SyntaxNode<'a>) -> Option<Self> {
        let property = node.child(PROPERTY)?;
        Some(Decl { node, property, value: node.child(VALUE) })
    }

    /// The property name in lowercase, or an empty string when it is built from
    /// interpolation or is a preprocessor variable.
    #[must_use]
    pub fn name(&self) -> String {
        if self.property.children().any(|c| c.kind() == INTERPOLATION) {
            return String::new();
        }
        let raw = self.property.text();
        // The usual property is plain lowercase ASCII without whitespace: one copy.
        if raw.iter().all(|b| b.is_ascii_lowercase() || *b == b'-' || b.is_ascii_digit()) {
            return std::str::from_utf8(raw).unwrap_or_default().to_owned();
        }
        let mut text: String = String::from_utf8_lossy(raw).split_whitespace().collect();
        if !text.starts_with("--") {
            text.make_ascii_lowercase();
        }
        text
    }

    /// Whether the property is a variable of SCSS or Less rather than a CSS property.
    #[must_use]
    pub fn is_variable(&self) -> bool {
        self.property.first_token().is_some_and(|t| t.kind() == VARIABLE || t.kind() == AT_KEYWORD)
    }

    #[must_use]
    pub fn important(&self) -> bool {
        self.value.is_some_and(|v| v.children().any(|c| c.kind() == IMPORTANT))
    }

    /// The parts of the value, without `!important` and flags.
    #[must_use]
    pub fn parts(&self) -> Vec<Element<'a>> {
        self.value.map_or_else(Vec::new, |v| {
            v.elements().filter(|e| !matches!(e.kind(), k if k == IMPORTANT || k == FLAG)).collect()
        })
    }

    /// The value as written with whitespace collapsed, without `!important`.
    #[must_use]
    pub fn value_text(&self) -> String {
        let Some(value) = self.value else { return String::new() };
        let skipped: Vec<std::ops::Range<u32>> = value
            .children()
            .filter(|c| c.kind() == IMPORTANT || c.kind() == FLAG)
            .map(SyntaxNode::token_ids)
            .collect();
        let mut out = String::new();
        for token in value.tokens() {
            if skipped.iter().any(|r| r.contains(&token.id().0)) {
                continue;
            }
            if !out.is_empty() && token.leading_trivia().next().is_some() {
                out.push(' ');
            }
            out.push_str(&String::from_utf8_lossy(token.text()));
        }
        out
    }

    /// Whether the value depends on something not known from the source: a preprocessor
    /// variable, interpolation, `var()`, `env()` or `attr()`, or a function that is not
    /// one of CSS.
    #[must_use]
    pub fn dynamic(&self, dialect: Dialect) -> bool {
        let Some(value) = self.value else { return false };
        std::iter::once(value).chain(value.descendants()).any(|n| {
            n.kind() == INTERPOLATION
                || n.kind() == FUNCTION && {
                    let name = function_name(n);
                    matches!(name.as_str(), "var" | "env" | "attr" | "if")
                        || dialect != Dialect::CSS && !crate::data::listed(crate::data::FUNCTIONS, &name)
                }
        }) || value.tokens().any(|t| {
            t.kind() == VARIABLE
                || t.kind() == AT_KEYWORD
                || dialect != Dialect::CSS && matches!(t.text(), b"~" | b"@" | b"$")
                || t.text().contains(&b'$') && dialect == Dialect::SCSS
        })
    }

    /// The block the declaration is in, and the rule or at-rule that owns it.
    #[must_use]
    pub fn owner(&self) -> Option<SyntaxNode<'a>> {
        self.node.parent().filter(|b| b.kind() == BLOCK).and_then(SyntaxNode::parent)
    }
}

/// The lowercase name of a function node.
#[must_use]
pub fn function_name(function: SyntaxNode<'_>) -> String {
    function
        .child_token(IDENT)
        .map(|t| String::from_utf8_lossy(t.text()).to_ascii_lowercase())
        .unwrap_or_default()
}

/// The declarations directly in a block.
pub fn declarations(block: SyntaxNode<'_>) -> impl Iterator<Item = Decl<'_>> {
    block.children().filter(|c| c.kind() == DECLARATION).filter_map(Decl::of)
}

/// The lowercase name of an at-rule without `@`.
#[must_use]
pub fn at_rule_name(at_rule: SyntaxNode<'_>) -> String {
    at_rule
        .child_token(AT_KEYWORD)
        .map(|t| String::from_utf8_lossy(&t.text()[1..]).to_ascii_lowercase())
        .unwrap_or_default()
}

/// The name of the closest at-rule around a node.
#[must_use]
pub fn enclosing_at_rule(node: SyntaxNode<'_>) -> Option<String> {
    node.ancestors().find(|a| a.kind() == AT_RULE).map(at_rule_name)
}

/// Whether a node is inside a rule, at any depth.
#[must_use]
pub fn in_rule(node: SyntaxNode<'_>) -> bool {
    node.ancestors().any(|a| a.kind() == RULE)
}

/// Whether a node sits at the top level of the stylesheet.
#[must_use]
pub fn top_level(node: SyntaxNode<'_>) -> bool {
    node.parent().is_some_and(|p| p.kind() == STYLESHEET)
}

/// The text of a token as a string.
#[must_use]
pub fn text(token: SyntaxToken<'_>) -> String {
    String::from_utf8_lossy(token.text()).into_owned()
}

/// The text of a node with whitespace collapsed to single spaces.
#[must_use]
pub fn collapsed(node: SyntaxNode<'_>) -> String {
    String::from_utf8_lossy(node.text()).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The numeric value and unit of a number, percentage or dimension token.
#[must_use]
pub fn number(token: SyntaxToken<'_>) -> Option<(f64, String)> {
    let text = String::from_utf8_lossy(token.text()).into_owned();
    let split = text
        .char_indices()
        .find(|&(i, c)| {
            !(c.is_ascii_digit()
                || c == '.'
                || (i == 0 && (c == '+' || c == '-'))
                || ((c == 'e' || c == 'E')
                    && text[i + 1..].starts_with(|d: char| d.is_ascii_digit() || d == '-' || d == '+')
                    && i > 0))
        })
        .map_or(text.len(), |(i, _)| i);
    let value: f64 = text[..split].parse().ok()?;
    Some((value, text[split..].to_ascii_lowercase()))
}

/// Whether a token follows the one before it without whitespace or comments.
#[must_use]
pub fn glued(token: SyntaxToken<'_>) -> bool {
    token.leading_trivia().next().is_none()
}
