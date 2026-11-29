//! A typed view of Terraform files for the rules: blocks with their labels, attributes and
//! nested blocks, and the values of expressions that are written as literals.

use tx0_hcl::kind::*;
use tx0_syntax::{SyntaxNode, SyntaxTree};

/// A block, such as `resource "aws_s3_bucket" "logs" { ... }`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Block<'a>(pub(crate) SyntaxNode<'a>);

fn token_text(token: tx0_syntax::SyntaxToken<'_>) -> String {
    String::from_utf8_lossy(token.text()).into_owned()
}

impl<'a> Block<'a> {
    pub(crate) fn syntax(self) -> SyntaxNode<'a> {
        self.0
    }

    /// The block type: `resource`, `ingress`, ...
    pub(crate) fn keyword(self) -> String {
        self.0.first_token().map(token_text).unwrap_or_default()
    }

    /// The labels after the block type, without quotes.
    pub(crate) fn labels(self) -> Vec<String> {
        self.0
            .child_tokens()
            .skip(1)
            .take_while(|t| t.kind() != L_BRACE)
            .filter(|t| matches!(t.kind(), STRING | IDENT))
            .map(|t| unquote(&token_text(t)))
            .collect()
    }

    /// The attribute named `name`.
    pub(crate) fn attribute(self, name: &str) -> Option<SyntaxNode<'a>> {
        self.0
            .children()
            .find(|n| n.kind() == ATTRIBUTE && n.first_token().is_some_and(|t| t.text() == name.as_bytes()))
    }

    /// The expression of the attribute named `name`.
    pub(crate) fn get(self, name: &str) -> Option<Expr<'a>> {
        self.attribute(name).and_then(|a| a.children().next()).map(Expr)
    }

    /// The value of the attribute named `name`, as far as it is a literal.
    pub(crate) fn value(self, name: &str) -> Value {
        self.get(name).map_or(Value::Missing, Expr::value)
    }

    /// The nested blocks of a type.
    pub(crate) fn blocks(self, keyword: &'a str) -> impl Iterator<Item = Block<'a>> + 'a {
        self.0.children().filter(|n| n.kind() == BLOCK).map(Block).filter(move |b| b.keyword() == keyword)
    }

    pub(crate) fn block(self, keyword: &'a str) -> Option<Block<'a>> {
        self.blocks(keyword).next()
    }

    /// A value under nested blocks: `path(&["metadata_options", "http_tokens"])`.
    pub(crate) fn path(self, keys: &[&'a str]) -> Value {
        let Some((last, blocks)) = keys.split_last() else { return Value::Missing };
        let mut block = self;
        for key in blocks {
            match block.block(key) {
                Some(inner) => block = inner,
                None => return Value::Missing,
            }
        }
        block.value(last)
    }

    /// The attributes of the block, by name.
    pub(crate) fn attributes(self) -> impl Iterator<Item = (String, SyntaxNode<'a>)> {
        self.0
            .children()
            .filter(|n| n.kind() == ATTRIBUTE)
            .filter_map(|a| Some((token_text(a.first_token()?), a)))
    }
}

/// An expression.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Expr<'a>(pub(crate) SyntaxNode<'a>);

/// The value of an expression, as far as it is written as a literal.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Missing,
    Unknown,
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    List(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    pub(crate) fn is_true(&self) -> bool {
        matches!(self, Self::Bool(true)) || matches!(self, Self::Str(s) if s == "true")
    }

    pub(crate) fn is_false(&self) -> bool {
        matches!(self, Self::Bool(false)) || matches!(self, Self::Str(s) if s == "false")
    }

    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) | Self::Number(s) => Some(s),
            _ => None,
        }
    }

    /// The strings of a list, or the string itself.
    pub(crate) fn strings(&self) -> Vec<String> {
        match self {
            Self::Str(s) | Self::Number(s) => vec![s.clone()],
            Self::List(items) => items.iter().filter_map(|i| i.as_str().map(str::to_owned)).collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Self::Object(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn from_json(json: &tx0_json::Value) -> Self {
        match json {
            tx0_json::Value::Null => Self::Null,
            tx0_json::Value::Bool(b) => Self::Bool(*b),
            tx0_json::Value::Number(_) => Self::Unknown,
            tx0_json::Value::String(s) => Self::Str(s.clone()),
            tx0_json::Value::Array(items) => Self::List(items.iter().map(Self::from_json).collect()),
            tx0_json::Value::Object(items) => {
                Self::Object(items.iter().map(|(k, v)| (k.clone(), Self::from_json(v))).collect())
            }
        }
    }
}

/// A quoted string's text without its quotes and escapes; templates keep `${...}`.
pub(crate) fn unquote(text: &str) -> String {
    let inner = text.strip_prefix('"').map_or(text, |t| t.strip_suffix('"').unwrap_or(t));
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl<'a> Expr<'a> {
    pub(crate) fn syntax(self) -> SyntaxNode<'a> {
        self.0
    }

    pub(crate) fn text(self) -> String {
        String::from_utf8_lossy(self.0.text()).into_owned()
    }

    pub(crate) fn value(self) -> Value {
        let node = self.0;
        match node.kind() {
            LITERAL => {
                let text = node.first_token().map(token_text).unwrap_or_default();
                match text.as_str() {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    "null" => Value::Null,
                    _ => Value::Number(text),
                }
            }
            TEMPLATE => {
                let text = node.first_token().map(token_text).unwrap_or_default();
                if text.contains("${") || text.contains("%{") {
                    Value::Unknown
                } else {
                    Value::Str(unquote(&text))
                }
            }
            HEREDOC_EXPR => {
                let text = node.first_token().map(token_text).unwrap_or_default();
                let body = text.split_once('\n').map_or("", |(_, b)| b);
                let body = body.rsplit_once('\n').map_or("", |(b, _)| b);
                // A heredoc of JSON, as policies are often written.
                match tx0_json::parse(body.trim()) {
                    Ok(json) if !body.contains("${") => Value::from_json(&json),
                    _ => Value::Unknown,
                }
            }
            TUPLE => Value::List(node.children().map(|n| Expr(n).value()).collect()),
            OBJECT => Value::Object(
                node.children()
                    .filter(|n| n.kind() == OBJECT_ITEM)
                    .filter_map(|item| {
                        let mut parts = item.children();
                        let key = parts.next()?;
                        let value = parts.next().map_or(Value::Missing, |v| Expr(v).value());
                        let key = match key.kind() {
                            VARIABLE => token_text(key.first_token()?),
                            _ => Expr(key).value().as_str()?.to_owned(),
                        };
                        Some((key, value))
                    })
                    .collect(),
            ),
            PAREN => node.children().next().map_or(Value::Unknown, |n| Expr(n).value()),
            FUNCTION_CALL if node.first_token().is_some_and(|t| t.text() == b"jsonencode") => node
                .child(ARG_LIST)
                .and_then(|args| args.children().next())
                .map_or(Value::Unknown, |n| Expr(n).value()),
            _ => Value::Unknown,
        }
    }
}

/// A top-level block of a file: a resource, data source, module, variable, output, provider
/// or other.
#[derive(Debug)]
pub(crate) struct TopBlock {
    pub(crate) id: tx0_syntax::NodeId,
    pub(crate) keyword: String,
    pub(crate) labels: Vec<String>,
}

/// The top-level blocks of a file.
#[derive(Debug, Default)]
pub(crate) struct File {
    pub(crate) blocks: Vec<TopBlock>,
}

impl File {
    pub(crate) fn new(tree: &SyntaxTree) -> Self {
        let blocks = tree
            .root()
            .children()
            .filter(|n| n.kind() == BLOCK)
            .map(|n| {
                let block = Block(n);
                TopBlock { id: n.id(), keyword: block.keyword(), labels: block.labels() }
            })
            .collect();
        Self { blocks }
    }
}
