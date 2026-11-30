use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BLOCK, CHECKED_STMT, DO_STMT, ELSE_KW, EMPTY_STMT, FIXED_STMT, FOR_STMT, FOREACH_STMT, IF_STMT,
    LOCK_STMT, SWITCH_SECTION, SWITCH_STMT, TRY_STMT, UNSAFE_STMT, USING_STMT, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, SyntaxToken};

use super::info;

/// Without braces, the body of an `if`, `else` or loop is one statement, whatever the
/// indentation says. Two layouts mislead: a body on its own line that is not indented
/// deeper than its statement, which reads as if it always ran, and a statement after the
/// body that is indented like the body, which reads as if it ran only with it. Bodies that
/// are themselves control statements, as in loops stacked at one depth, are left alone.
/// Indentations are compared only when one is a prefix of the other, so that lines indented
/// with tabs and lines indented with spaces, whose depths depend on the editor, are never
/// compared; preprocessor directives between the lines, and for the second layout comment
/// lines, which often hold code taken out, also leave the place alone.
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
                    let Some(first) = body.first_token() else { continue };
                    let start = first.text_range().start;
                    let after_condition =
                        previous(first).is_some_and(|p| same_line(text, p.text_range().start, start));
                    if same_line(text, head, start) || after_condition || !starts_line(text, start) {
                        continue;
                    }
                    let (inner, outer) = (indent_at(text, start), indent_at(text, head));
                    if outer.starts_with(inner) && !between_lines_with(text, head, start, b'#') {
                        found.push((
                            body,
                            "this body is not indented deeper than the statement it belongs to",
                        ));
                    }
                }
                let Some(&(head, last)) = bodies.last() else { continue };
                if !stmt.parent().is_some_and(|p| p.kind() == BLOCK || p.kind() == SWITCH_SECTION) {
                    continue;
                }
                let Some(next) = stmt.next_sibling() else { continue };
                let (Some(body_first), Some(next_first)) = (last.first_token(), next.first_token()) else {
                    continue;
                };
                let (body_start, next_start) = (body_first.text_range().start, next_first.text_range().start);
                if same_line(text, head, body_start)
                    || !starts_line(text, body_start)
                    || !starts_line(text, next_start)
                {
                    continue;
                }
                let (outer, inner) = (indent_at(text, head), indent_at(text, body_start));
                if inner.len() > outer.len()
                    && inner.starts_with(outer)
                    && indent_at(text, next_start) == inner
                    && !between_lines_with(text, body_start, next_start, b'#')
                    && !between_lines_with(text, body_start, next_start, b'/')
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
    let open = |n: &SyntaxNode<'_>| {
        ![
            BLOCK,
            EMPTY_STMT,
            IF_STMT,
            FOR_STMT,
            FOREACH_STMT,
            WHILE_STMT,
            DO_STMT,
            TRY_STMT,
            SWITCH_STMT,
            LOCK_STMT,
            USING_STMT,
            FIXED_STMT,
            CHECKED_STMT,
            UNSAFE_STMT,
        ]
        .contains(&n.kind())
    };
    let mut out = Vec::new();
    if stmt.kind() == IF_STMT {
        let mut children = stmt.children();
        if let Some(then) = children.nth(1)
            && open(&then)
        {
            out.push((keyword(stmt), then));
        }
        if let (Some(otherwise), Some(word)) = (children.next(), stmt.child_token(ELSE_KW))
            && open(&otherwise)
        {
            out.push((word.text_range().start, otherwise));
        }
    } else if let Some(body) = stmt.children().last().filter(|b| open(b)) {
        out.push((keyword(stmt), body));
    }
    out
}

fn line_start(text: &[u8], offset: u32) -> usize {
    let offset = (offset as usize).min(text.len());
    text[..offset].iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1)
}

fn indent_at(text: &[u8], offset: u32) -> &[u8] {
    let start = line_start(text, offset);
    let len = text[start..].iter().take_while(|b| **b == b' ' || **b == b'\t').count();
    &text[start..start + len]
}

/// Whether a line that starts between two offsets begins, after its indentation, with the
/// given byte: `#` for a preprocessor directive, `/` for a comment.
fn between_lines_with(text: &[u8], from: u32, to: u32, first: u8) -> bool {
    let range = text.get(from as usize..(to as usize).min(text.len())).unwrap_or_default();
    range
        .split(|b| *b == b'\n')
        .skip(1)
        .any(|line| line.iter().find(|b| **b != b' ' && **b != b'\t').is_some_and(|b| *b == first))
}

fn starts_line(text: &[u8], offset: u32) -> bool {
    let start = line_start(text, offset);
    text[start..offset as usize].iter().all(|b| *b == b' ' || *b == b'\t')
}

fn same_line(text: &[u8], a: u32, b: u32) -> bool {
    let (low, high) = if a <= b { (a, b) } else { (b, a) };
    !text.get(low as usize..(high as usize).min(text.len())).unwrap_or_default().contains(&b'\n')
}

fn previous(token: SyntaxToken<'_>) -> Option<SyntaxToken<'_>> {
    token.prev_token()
}
