//! What the rules about `use` imports share: the imports of a file and their aliases.

use tx0_php::kind::{
    AS_KW, CONST_KW, FUNCTION_KW, IDENT, NAME, QUALIFIED_NAME, USE_DECL, USE_GROUP, USE_ITEM,
};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

/// One imported name.
pub(crate) struct Import<'a> {
    pub(crate) item: SyntaxNode<'a>,
    /// The name it is known by in the file.
    pub(crate) alias: String,
    /// The full name, lowercase, without a leading backslash.
    pub(crate) target: String,
    /// `class`, `function` or `const`.
    pub(crate) kind: &'static str,
}

/// The `use` imports of the file, outside classes, in text order.
pub(crate) fn imports<'a>(cx: &Context<'a>) -> Vec<Import<'a>> {
    let mut out = Vec::new();
    for decl in cx.nodes_of(USE_DECL) {
        let kind = decl_kind(decl);
        for child in decl.children() {
            match child.kind() {
                USE_ITEM => out.extend(import(child, "", kind)),
                USE_GROUP => {
                    let prefix = child
                        .child_tokens()
                        .find(|t| t.kind() == IDENT || t.kind() == QUALIFIED_NAME)
                        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                        .unwrap_or_default();
                    for item in child.children().filter(|c| c.kind() == USE_ITEM) {
                        out.extend(import(item, &prefix, item_kind(item).unwrap_or(kind)));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn decl_kind(decl: SyntaxNode<'_>) -> &'static str {
    match decl.child_tokens().nth(1).map(tx0_syntax::SyntaxToken::kind) {
        Some(FUNCTION_KW) => "function",
        Some(CONST_KW) => "const",
        _ => "class",
    }
}

fn item_kind(item: SyntaxNode<'_>) -> Option<&'static str> {
    match item.first_token()?.kind() {
        FUNCTION_KW => Some("function"),
        CONST_KW => Some("const"),
        _ => None,
    }
}

fn import<'a>(item: SyntaxNode<'a>, prefix: &str, kind: &'static str) -> Option<Import<'a>> {
    let name =
        item.child_tokens().find(|t| t.kind() != FUNCTION_KW && t.kind() != CONST_KW && t.kind() != AS_KW)?;
    let written = String::from_utf8_lossy(name.text()).into_owned();
    let full = if prefix.is_empty() { written.clone() } else { format!("{prefix}\\{written}") };
    let full = full.trim_start_matches('\\').to_owned();
    let alias = match item.child(NAME) {
        Some(n) => String::from_utf8_lossy(n.text()).into_owned(),
        None => full.rsplit('\\').next().unwrap_or(&full).to_owned(),
    };
    Some(Import { item, alias, target: full.to_ascii_lowercase(), kind })
}
