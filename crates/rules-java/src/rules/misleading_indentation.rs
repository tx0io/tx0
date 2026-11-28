use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BLOCK, DO_STMT, EMPTY_STMT, FOR_STMT, FOREACH_STMT, IF_STMT, SWITCH_GROUP, WHILE_STMT};
use tx0_syntax::SyntaxNode;

use super::layout::{first_real_token, indent_at, same_line, starts_line, width};

/// Without braces, the body of an `if`, `else` or loop is one statement, whatever the
/// indentation says. Two layouts mislead: a body on its own line that is not indented
/// deeper than its statement, which reads as if it always ran, and a statement after the
/// body that is indented like the body, which reads as if it ran only with it.
pub(crate) struct MisleadingIndentation(RuleInfo);

impl MisleadingIndentation {
    pub(crate) fn new() -> Self {
        Self(info(
            "misleading-indentation",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the indentation around a body without braces suggests other statements belong to it than do",
        ))
    }
}

impl Default for MisleadingIndentation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MisleadingIndentation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text().as_bytes();
        let mut found = Vec::new();
        for kind in [IF_STMT, FOR_STMT, FOREACH_STMT, WHILE_STMT] {
            for stmt in cx.nodes_of(kind) {
                let bodies = bodies(stmt);
                for &(head, body) in &bodies {
                    let Some(first) = first_real_token(body) else { continue };
                    let start = first.text_range().start;
                    let after_condition = super::layout::previous_real(first)
                        .is_some_and(|p| same_line(text, p.text_range().start, start));
                    if same_line(text, head, start) || after_condition {
                        continue;
                    }
                    if width(indent_at(text, start)) <= width(indent_at(text, head)) {
                        found.push((
                            body,
                            "this body is not indented deeper than the statement it belongs to",
                        ));
                    }
                }
                let Some(&(head, last)) = bodies.last() else { continue };
                let Some(parent) = stmt.parent().filter(|p| p.kind() == BLOCK || p.kind() == SWITCH_GROUP)
                else {
                    continue;
                };
                if parent.kind() == IF_STMT {
                    continue;
                }
                let Some(next) = stmt.next_sibling() else { continue };
                let (Some(body_first), Some(next_first)) = (first_real_token(last), first_real_token(next))
                else {
                    continue;
                };
                let (body_start, next_start) = (body_first.text_range().start, next_first.text_range().start);
                if same_line(text, head, body_start)
                    || !starts_line(text, body_start)
                    || !starts_line(text, next_start)
                {
                    continue;
                }
                let body_depth = width(indent_at(text, body_start));
                if body_depth > width(indent_at(text, head))
                    && width(indent_at(text, next_start)) == body_depth
                {
                    found.push((next, "this statement is indented like the body above it but runs after it"));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        found.dedup_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// The bodies without braces of a control statement, each with the offset of the keyword
/// that introduces it. The `if` of an `else if` is left to its own visit.
fn bodies(stmt: SyntaxNode<'_>) -> Vec<(u32, SyntaxNode<'_>)> {
    let keyword = |s: SyntaxNode<'_>| s.first_token().map_or(0, |t| t.text_range().start);
    let mut out = Vec::new();
    // A body that is itself a control statement is the stacked-loop idiom, as in
    // `for (a : as)` over `for (b : bs)` at one depth, and is left alone.
    let open = |n: &SyntaxNode<'_>| {
        ![
            BLOCK,
            EMPTY_STMT,
            IF_STMT,
            FOR_STMT,
            FOREACH_STMT,
            WHILE_STMT,
            DO_STMT,
            tx0_java::kind::TRY_STMT,
            tx0_java::kind::SWITCH_STMT,
            tx0_java::kind::SYNCHRONIZED_STMT,
        ]
        .contains(&n.kind())
    };
    if stmt.kind() == IF_STMT {
        let mut children = stmt.children();
        if let Some(then) = children.nth(1)
            && open(&then)
        {
            out.push((keyword(stmt), then));
        }
        if let (Some(otherwise), Some(word)) = (children.next(), stmt.child_token(tx0_java::kind::ELSE_KW))
            && open(&otherwise)
        {
            out.push((word.text_range().start, otherwise));
        }
    } else if stmt.kind() != DO_STMT
        && let Some(body) = stmt.children().last().filter(|b| open(b))
    {
        out.push((keyword(stmt), body));
    }
    out
}
