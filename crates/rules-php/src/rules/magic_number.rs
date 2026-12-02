use std::collections::HashSet;

use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode};

use crate::syntax::{Call, int_value};

rule! {
    /// `if ($attempts > 7)` or `$price * 1.19`: a number without a name leaves the reader
    /// to guess what it stands for, and the same number for the same purpose has to be
    /// found and changed everywhere. A named constant explains it once. 0, 1, 2, -1, 10,
    /// 100 and 1000, and numbers in constants, defaults, array keys, indexes, `case`
    /// labels and tables of numbers (arrays of eight or more numbers, as the S-box of a
    /// cipher), are left alone.
    MagicNumber,
    "magic-number",
    All,
    Note,
    ["maintainability"],
    "a number is written in the code without a name",
}

/// Whether a number stands where it names itself: in a constant, a default, a key, an
/// index, a `case` label or `define()`.
fn named_place(literal: SyntaxNode<'_>, tables: &HashSet<NodeId>) -> bool {
    let mut node = literal;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            PREFIX_EXPR | PAREN_EXPR => node = parent,
            CONST_ITEM | PARAM | PROPERTY_ITEM | STATIC_VAR | ENUM_CASE | CASE_CLAUSE | DECLARE_ITEM
            | MATCH_ARM => return true,
            ARRAY_ELEMENT => {
                let key = parent.first_child() == Some(node) && parent.children().count() > 1;
                return key || parent.parent().is_some_and(|array| tables.contains(&array.id()));
            }
            INDEX_EXPR => return parent.first_child() != Some(node),
            ARG_LIST => {
                return parent.parent().and_then(Call::of).is_some_and(|c| {
                    matches!(
                        c.name(),
                        "define"
                            | "round"
                            | "number_format"
                            | "str_pad"
                            | "substr"
                            | "mb_substr"
                            | "array_slice"
                            | "http_response_code"
                            | "chmod"
                            | "mkdir"
                            | "umask"
                    )
                });
            }
            _ => return false,
        }
    }
    false
}

/// The arrays of the file that are tables of numbers, such as the S-boxes of a cipher or a
/// lookup table: at least eight elements, all numbers. The table names its entries.
fn tables(cx: &Context<'_>) -> HashSet<NodeId> {
    cx.nodes_of(ARRAY_EXPR)
        .filter(|array| {
            let mut count = 0;
            let numbers = array.children().filter(|e| e.kind() == ARRAY_ELEMENT).all(|e| {
                count += 1;
                e.children().last().is_some_and(|v| {
                    let v = if v.kind() == PREFIX_EXPR { v.first_child().unwrap_or(v) } else { v };
                    v.kind() == LITERAL && v.first_token().is_some_and(|t| matches!(t.kind(), INT | FLOAT))
                })
            });
            numbers && count >= 8
        })
        .map(SyntaxNode::id)
        .collect()
}

fn check(cx: &mut Context<'_>) {
    let tables = tables(cx);
    let mut found = Vec::new();
    for literal in cx.nodes_of(LITERAL) {
        let Some(token) = literal.first_token() else { continue };
        let known = match token.kind() {
            INT => int_value(literal).is_some_and(|v| matches!(v, -1..=2 | 10 | 100 | 1000)),
            FLOAT => matches!(token.text(), b"0.0" | b"1.0" | b"0.5" | b"2.0"),
            _ => true,
        };
        if !known && !named_place(literal, &tables) {
            found.push((literal, String::from_utf8_lossy(token.text()).into_owned()));
        }
    }
    for (literal, text) in found {
        cx.report(literal, format!("`{text}` has no name")).note("give it a named constant").emit();
    }
}
