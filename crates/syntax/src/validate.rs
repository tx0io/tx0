use std::fmt;

use crate::parser::TOMBSTONE;
use crate::{SyntaxKind, SyntaxTree};

/// A broken invariant of a tree. Trees from the builder never have one; the validator is
/// for tests and fuzzers of parsers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidTree(String);

impl fmt::Display for InvalidTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InvalidTree {}

macro_rules! ensure {
    ($condition:expr, $($message:tt)+) => {
        if !$condition {
            return Err(InvalidTree(format!($($message)+)));
        }
    };
}

impl SyntaxTree {
    /// Checks every structural invariant: tokens and trivia tile the text, the token
    /// stream ends with its only EOF, nodes nest in preorder with consistent subtree ends,
    /// token ranges and parents, and errors lie inside the text.
    ///
    /// # Errors
    ///
    /// Describes the first broken invariant.
    pub fn validate(&self) -> Result<(), InvalidTree> {
        self.validate_text()?;
        self.validate_nodes()?;
        let len = self.text.bytes().len();
        for error in &self.errors {
            ensure!(error.range.end as usize <= len, "error {error} lies outside the text");
        }
        ensure!(self.errors.is_sorted_by_key(|error| error.range), "errors are not sorted");
        Ok(())
    }

    fn validate_text(&self) -> Result<(), InvalidTree> {
        let tokens = &self.tokens;
        let len = self.text.bytes().len();
        ensure!(!tokens.is_empty(), "there are no tokens");
        let last = tokens.len() - 1;
        ensure!(tokens[last].kind == SyntaxKind::EOF, "the last token is not EOF");
        ensure!(tokens[last].start as usize == len, "EOF does not start at the end of the text");
        ensure!(tokens[0].trivia == 0, "trivia before the first token is not owned by it");
        let mut at = 0;
        for (index, token) in tokens.iter().enumerate() {
            ensure!(index == last || token.kind != SyntaxKind::EOF, "EOF before the end at token {index}");
            let pieces = self.leading_trivia(index);
            ensure!(pieces.start <= pieces.end, "trivia of token {index} goes backwards");
            ensure!(pieces.end <= self.trivia.len(), "trivia of token {index} is out of bounds");
            for piece in pieces {
                let start = self.trivia[piece].start;
                ensure!(start as usize == at, "trivia piece {piece} starts at {start}, expected {at}");
                let range = self.trivia_range(index, piece);
                ensure!(!range.is_empty(), "trivia piece {piece} is empty");
                at = range.end as usize;
            }
            ensure!(token.start as usize == at, "token {index} starts at {}, expected {at}", token.start);
            let range = self.token_range(index);
            ensure!(range.start <= range.end, "token {index} ends before it starts");
            at = range.end as usize;
        }
        ensure!(at == len, "tokens and trivia end at {at}, the text at {len}");
        Ok(())
    }

    fn validate_nodes(&self) -> Result<(), InvalidTree> {
        let nodes = &self.nodes;
        ensure!(!nodes.is_empty(), "there is no root");
        ensure!(self.parents.len() == nodes.len(), "parents and nodes differ in length");
        let root = nodes[0];
        ensure!(root.subtree_end as usize == nodes.len(), "the root does not contain every node");
        ensure!(root.first_token == 0, "the root does not start at the first token");
        ensure!(root.end_token as usize == self.tokens.len(), "the root does not end at EOF");
        ensure!(self.parents[0] == u32::MAX, "the root has a parent");
        // Open ancestors of the current node, with the token where their next child may start.
        let mut open: Vec<(u32, u32)> = vec![(0, 0)];
        for (index, node) in nodes.iter().enumerate().skip(1) {
            let id = u32::try_from(index).expect("node ids fit in u32");
            ensure!(node.kind != TOMBSTONE, "node {index} is a tombstone");
            while open.last().is_some_and(|&(parent, _)| nodes[parent as usize].subtree_end <= id) {
                open.pop();
            }
            let Some(&mut (parent, ref mut next_token)) = open.last_mut() else {
                return Err(InvalidTree(format!("node {index} lies outside the root")));
            };
            let outer = nodes[parent as usize];
            ensure!(
                self.parents[index] == parent,
                "node {index} has parent {}, expected {parent}",
                self.parents[index]
            );
            ensure!(node.subtree_end > id, "node {index} has an empty subtree");
            ensure!(node.subtree_end <= outer.subtree_end, "node {index} ends after its parent");
            ensure!(node.first_token <= node.end_token, "tokens of node {index} go backwards");
            ensure!(node.first_token >= *next_token, "node {index} overlaps its previous sibling");
            ensure!(node.end_token <= outer.end_token, "tokens of node {index} end after its parent's");
            *next_token = node.end_token;
            open.push((id, node.first_token));
        }
        Ok(())
    }
}
