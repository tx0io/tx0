use tx0_c::kind::{
    BREAK_STMT, CALL_EXPR, CASE_LABEL, COMPOUND_STMT, DECLARATION, DEFAULT_LABEL, EMPTY_STMT, EXPR_STMT,
    IF_STMT, LABELED_STMT, NAME_REF, SWITCH_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, known_function};
use crate::scope::Scopes;
use crate::syntax::{Call, is_directive, is_statement};

/// A case of a `switch` whose statements run on into the next case, without `break`,
/// `return`, `goto` or `continue` at their end: often a `break` was forgotten.
///
/// Falling through on purpose is marked with a comment that says so, such as `/* fall
/// through */` or `// FALLTHRU`, with the kernel's `fallthrough;`, with
/// `__attribute__((fallthrough))` or `[[fallthrough]]`, or with a macro whose name says
/// `fallthrough`, and those cases are left alone. So is a case whose last statement calls
/// a function of the program, which may not return, or is a name alone, which may be a
/// macro that jumps, one with a directive at its end, and one that falls into a case that
/// only breaks.
pub(crate) struct Fallthrough(RuleInfo);

impl Fallthrough {
    pub(crate) fn new() -> Self {
        Self(info(
            "fallthrough",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a case of a switch falls through into the next one without saying so",
        ))
    }
}

impl Default for Fallthrough {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Fallthrough {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for switch in cx.nodes_of(SWITCH_STMT) {
            let Some(body) = switch.children().find(|c| c.kind() == COMPOUND_STMT) else { continue };
            let children: Vec<_> = body.children().collect();
            // The last statement of the current case, once it has one.
            let mut last: Option<SyntaxNode<'_>> = None;
            let mut in_case = false;
            for child in &children {
                if is_directive(child.kind()) {
                    last = None;
                    continue;
                }
                if starts_case(*child) {
                    in_case = true;
                    // Falling into a case that only breaks changes nothing.
                    let only_breaks = labeled_statement(*child).is_some_and(|s| s.kind() == BREAK_STMT);
                    if let Some(previous) = last.filter(|_| !only_breaks) {
                        let between = cx
                            .text()
                            .get(previous.text_range().start as usize..child.text_range().start as usize)
                            .unwrap_or_default();
                        let leading = child
                            .first_token()
                            .map(|t| {
                                t.leading_trivia()
                                    .map(|p| String::from_utf8_lossy(p.text()).into_owned())
                                    .collect::<String>()
                            })
                            .unwrap_or_default();
                        if falls_through(&scopes, previous)
                            && !marked(between)
                            && !marked(&leading)
                            && as_written(&scopes, previous)
                        {
                            let label = child.first_child().unwrap_or(*child);
                            cx.report(label, "the case before falls through into this one")
                                .label(previous, "runs on into the next case")
                                .note("end the case with `break`, or say with a comment that falling through is meant")
                                .emit();
                        }
                    }
                    last = labeled_statement(*child);
                } else if in_case && (is_statement(child.kind()) || child.kind() == DECLARATION) {
                    last = Some(*child);
                }
            }
        }
    }
}

/// Whether a statement starts a case: it carries a `case` or `default` label.
fn starts_case(stmt: SyntaxNode<'_>) -> bool {
    stmt.kind() == LABELED_STMT
        && stmt.children().any(|c| c.kind() == CASE_LABEL || c.kind() == DEFAULT_LABEL)
}

/// The statement after the labels of a labeled statement, if any.
fn labeled_statement(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    stmt.children().filter(|c| is_statement(c.kind()) || c.kind() == DECLARATION).last()
}

/// Whether the last statement of a case certainly runs on into the next case, if it is
/// reached: it is not empty, and it can complete as far as the syntax shows.
fn falls_through(scopes: &Scopes<'_>, stmt: SyntaxNode<'_>) -> bool {
    stmt.kind() != EMPTY_STMT && runs_on(scopes, stmt)
}

/// Whether a statement can complete normally: it calls nothing that may not return, and
/// some path through it reaches its end.
fn runs_on(scopes: &Scopes<'_>, stmt: SyntaxNode<'_>) -> bool {
    let kind = stmt.kind();
    if kind == EMPTY_STMT {
        return true;
    }
    if kind == EXPR_STMT || kind == DECLARATION {
        // A name alone, as `return_VOID;`, is a macro that may jump.
        let bare = stmt.first_child().is_some_and(|e| e.kind() == NAME_REF);
        return !bare && returning_calls(scopes, stmt);
    }
    if kind == COMPOUND_STMT {
        return stmt.children().all(|c| !is_directive(c.kind()) && runs_on(scopes, c));
    }
    if kind == IF_STMT {
        let parts: Vec<_> = stmt.children().collect();
        return match parts.as_slice() {
            [condition, _] => returning_calls(scopes, *condition),
            [condition, then, otherwise] => {
                returning_calls(scopes, *condition) && (runs_on(scopes, *then) || runs_on(scopes, *otherwise))
            }
            _ => false,
        };
    }
    false
}

/// Whether every call in a node is to a function of the C library that returns.
fn returning_calls(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    std::iter::once(node).chain(node.descendants()).all(|n| {
        n.kind() != CALL_EXPR
            || Call::of(n).is_some_and(|c| {
                let name = c.name();
                known_function(scopes, name)
                    && !scopes.declares_function(name)
                    && name != b"exit"
                    && name != b"abort"
            })
    })
}

/// Whether text says that falling through is meant.
fn marked(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let fall = [
        "fall through",
        "fallthrough",
        "fall-through",
        "fallthru",
        "fall thru",
        "falls through",
        "falls thru",
        "falling through",
        "fall-thru",
        "no break",
        "nobreak",
    ];
    fall.iter().any(|f| lower.contains(f))
}
