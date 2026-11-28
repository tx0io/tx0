use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, FSTRING, LIST_EXPR, SET_EXPR, STRING, STRING_LIT, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;

/// `["read", "write" "admin"]`: two string literals next to each other are joined into
/// one, so the list has two items, `"read"` and `"writeadmin"`. In a list, tuple, set or
/// argument list, where the other items are separated by commas, that is almost always a
/// missing comma.
///
/// Reported are items made of string literals joined on one line, in a collection or
/// argument list with at least one other item. Literals joined across lines, the usual
/// way to split a long string, are left alone.
pub(crate) struct ImplicitConcatenation(RuleInfo);

impl ImplicitConcatenation {
    pub(crate) fn new() -> Self {
        Self(info(
            "implicit-concatenation",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "two string literals on one line are joined into one item of a list or call",
        ))
    }
}

impl Default for ImplicitConcatenation {
    fn default() -> Self {
        Self::new()
    }
}

/// The parts of a string literal: its plain strings and f-strings, in order.
fn parts(literal: SyntaxNode<'_>) -> Vec<(u32, u32)> {
    literal
        .elements()
        .filter_map(|e| match e {
            Element::Token(t) if t.kind() == STRING => Some((t.text_range().start, t.text_range().end)),
            Element::Node(n) if n.kind() == FSTRING => Some((n.text_range().start, n.text_range().end)),
            _ => None,
        })
        .collect()
}

impl Rule for ImplicitConcatenation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[STRING_LIT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text().as_bytes();
        for literal in cx.nodes_of(STRING_LIT) {
            let Some(parent) = literal.parent() else { continue };
            if ![LIST_EXPR, TUPLE_EXPR, SET_EXPR, ARG_LIST].contains(&parent.kind())
                || literal.elements().nth(1).is_none()
            {
                continue;
            }
            let parts = parts(literal);
            if parts.len() < 2 || parent.children().nth(1).is_none() {
                continue;
            }
            let joined = parts.windows(2).find(|pair| {
                let between = &text[pair[0].1 as usize..pair[1].0 as usize];
                !between.contains(&b'\n') && !between.contains(&b'\\')
            });
            let Some(pair) = joined else { continue };
            cx.report_span(
                tx0_diagnostics::Span::new(pair[0].0, pair[1].1),
                crate::symbol(literal),
                "these two strings are joined into one item; a comma may be missing between them",
            )
            .emit();
        }
    }
}
