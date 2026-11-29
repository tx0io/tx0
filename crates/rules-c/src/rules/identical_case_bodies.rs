use tx0_c::kind::{BREAK_STMT, COMPOUND_STMT, LABELED_STMT, SWITCH_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::same_tokens;

/// `case A: x = 1; break; ... case C: x = 1; break;`: the same code under two labels is
/// either a copy that should have been changed, or two labels that can share one clause.
///
/// The clauses must hold at least two statements besides the closing `break`.
pub(crate) struct IdenticalCaseBodies(RuleInfo);

impl IdenticalCaseBodies {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-case-bodies",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "two `case` clauses of a `switch` run the same statements",
        ))
    }
}

impl Default for IdenticalCaseBodies {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalCaseBodies {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(SWITCH_STMT).collect();
        for switch in found {
            let Some(body) = switch.children().last().filter(|b| b.kind() == COMPOUND_STMT) else { continue };
            if crate::syntax::has_directive(body) {
                continue;
            }
            // Clauses: a labeled statement and the statements after it up to the next label.
            let mut clauses: Vec<Vec<SyntaxNode<'_>>> = Vec::new();
            for child in body.children() {
                if child.kind() == LABELED_STMT {
                    clauses.push(
                        child
                            .children()
                            .filter(|c| {
                                crate::syntax::is_statement(c.kind()) || c.kind() == tx0_c::kind::DECLARATION
                            })
                            .collect(),
                    );
                } else if let Some(last) = clauses.last_mut() {
                    last.push(child);
                }
            }
            let significant: Vec<&[SyntaxNode<'_>]> = clauses
                .iter()
                .map(|c| match c.split_last() {
                    Some((last, rest)) if last.kind() == BREAK_STMT => rest,
                    _ => c.as_slice(),
                })
                .collect();
            // Clauses are found among the earlier ones with the same hash of their tokens, so
            // that a switch of thousands of clauses is not compared pair by pair.
            let mut by_hash: std::collections::HashMap<u64, Vec<usize>> = std::collections::HashMap::new();
            for (i, clause) in significant.iter().enumerate() {
                if clause.len() < 2 {
                    continue;
                }
                let hash = clause
                    .iter()
                    .fold(clause.len() as u64, |h, n| h.rotate_left(5) ^ tx0_syntax::shape::tokens_hash(*n));
                let earlier = by_hash.entry(hash).or_default();
                let same = earlier.iter().map(|&j| significant[j]).find(|other| {
                    other.len() == clause.len()
                        && other.iter().zip(clause.iter()).all(|(a, b)| same_tokens(*a, *b))
                });
                earlier.push(i);
                if let Some(other) = same {
                    cx.report(clause[0], "this clause runs the same statements as an earlier one")
                        .label(other[0], "the earlier clause")
                        .emit();
                }
            }
        }
    }
}
