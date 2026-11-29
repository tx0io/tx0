use tx0_c::kind::{COMPOUND_STMT, DO_STMT, ELSE_KW, EMPTY_STMT, FOR_STMT, IF_STMT, WHILE_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// `if (err) log(err); return err;` on two lines: without braces, a statement added under
/// the body runs whatever the condition, though the indentation says otherwise.
/// `else if` is left alone, and so are bodies on the line of their statement, as in
/// `if (!p) return;`, which a statement added below cannot be mistaken for. Only
/// bodies that run over more than one line count, where the missing braces are easiest
/// to overlook.
pub(crate) struct UnbracedBody(RuleInfo);

impl UnbracedBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "unbraced-body",
            Tier::All,
            Level::Warning,
            &["style"],
            "the body of an `if`, `else`, `for`, `while` or `do` is a single statement without braces",
        ))
    }
}

impl Default for UnbracedBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnbracedBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<SyntaxNode<'_>> = Vec::new();
        for kind in [IF_STMT, FOR_STMT, WHILE_STMT, DO_STMT] {
            for stmt in cx.nodes_of(kind) {
                let children: Vec<SyntaxNode<'_>> = stmt.children().collect();
                let bodies: Vec<SyntaxNode<'_>> = match kind {
                    k if k == IF_STMT => {
                        let mut b = children.get(1).copied().into_iter().collect::<Vec<_>>();
                        if stmt.child_token(ELSE_KW).is_some() {
                            b.extend(children.get(2).copied().filter(|e| e.kind() != IF_STMT));
                        }
                        b
                    }
                    k if k == DO_STMT => children.first().copied().into_iter().collect(),
                    _ => children.last().copied().into_iter().collect(),
                };
                for body in bodies {
                    // A body on the line of its `if` or loop cannot be mistaken for the next statement.
                    let own_line =
                        body.first_token().and_then(tx0_syntax::SyntaxToken::prev_token).is_some_and(|t| {
                            cx.text()
                                .as_bytes()
                                .get(t.text_range().end as usize..body.text_range().start as usize)
                                .unwrap_or_default()
                                .contains(&b'\n')
                        });
                    let multi_line = cx.text_of(body).trim_end().contains('\n');
                    if own_line
                        && multi_line
                        && body.kind() != COMPOUND_STMT
                        && body.kind() != EMPTY_STMT
                        && crate::syntax::is_statement(body.kind())
                    {
                        found.push(body);
                    }
                }
            }
        }
        found.sort_by_key(|b| b.text_range().start);
        for body in found {
            let Some(first) = body.first_token() else { continue };
            let range = first.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(body),
                "this body has no braces",
            )
            .emit();
        }
    }
}
