//! The YAML grammar. Block collections are found by columns: the entries of a mapping and
//! the dashes of a sequence stand in one column, and the content of a node is indented more
//! than the node that holds it, or follows on the same line.

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind};

use crate::kind::*;

/// Nesting deeper than this is an error, so that no input can exhaust the stack.
const MAX_DEPTH: u32 = 256;

pub(crate) struct Grammar<'c> {
    pub(crate) columns: &'c [u32],
    pub(crate) lines: &'c [u32],
}

impl Grammar<'_> {
    fn column(&self, p: &Parser<'_>) -> i64 {
        i64::from(self.columns.get(p.position()).copied().unwrap_or(0))
    }

    fn line(&self, p: &Parser<'_>, ahead: usize) -> u32 {
        self.lines.get(p.position() + ahead).copied().unwrap_or(u32::MAX)
    }

    /// Whether the token `ahead` places on starts a later line than the current one.
    fn new_line(&self, p: &Parser<'_>, before: u32) -> bool {
        self.line(p, 0) != before
    }

    pub(crate) fn file(&self, p: &mut Parser<'_>) {
        while !p.at_eof() {
            let start = p.position();
            self.document(p);
            if p.position() == start {
                p.error_and_bump("unexpected text", tx0_syntax::TokenSet::EMPTY);
            }
        }
    }

    fn document(&self, p: &mut Parser<'_>) {
        let m = p.start();
        while p.eat(DIRECTIVE) {}
        p.eat(DOC_START);
        while !p.at_eof() && !p.at(DOC_START) && !p.at(DOC_END) && !p.at(DIRECTIVE) {
            let start = p.position();
            self.node(p, -1, true);
            if p.position() == start {
                let e = p.start();
                p.error("unexpected token");
                p.bump();
                e.complete(p, SyntaxKind::ERROR);
            }
        }
        p.eat(DOC_END);
        m.complete(p, DOCUMENT);
    }

    fn at_scalar(p: &Parser<'_>) -> bool {
        p.at(PLAIN) || p.at(SINGLE_QUOTED) || p.at(DOUBLE_QUOTED) || p.at(ALIAS)
    }

    /// Whether the current token starts a mapping entry in block context: a key on the same
    /// line as the `:` after it, a `?`, or a `:` with an empty key.
    fn at_key(&self, p: &Parser<'_>) -> bool {
        if p.at(QUESTION) || p.at(COLON) {
            return true;
        }
        let mut ahead = 0;
        while matches!(p.nth(ahead), ANCHOR | TAG) && self.line(p, ahead) == self.line(p, 0) {
            ahead += 1;
        }
        let key = p.nth(ahead);
        let scalar = matches!(key, PLAIN | SINGLE_QUOTED | DOUBLE_QUOTED | ALIAS);
        scalar && p.nth(ahead + 1) == COLON && self.line(p, ahead + 1) == self.line(p, ahead)
    }

    /// A node whose block content is indented more than `parent`. `first` says the node may
    /// start on the current line whatever its column.
    fn node(&self, p: &mut Parser<'_>, parent: i64, first: bool) {
        if !p.enter(MAX_DEPTH) {
            p.error("nesting too deep");
            let m = p.start();
            p.bump();
            m.complete(p, SyntaxKind::ERROR);
            return;
        }
        self.node_inner(p, parent, first);
        p.leave();
    }

    fn node_inner(&self, p: &mut Parser<'_>, parent: i64, first: bool) {
        if p.at_eof() || p.at(DOC_START) || p.at(DOC_END) || p.at(DIRECTIVE) {
            return;
        }
        let column = self.column(p);
        if !first && column <= parent {
            return;
        }
        if self.at_key(p) {
            self.block_mapping(p, column);
            return;
        }
        let line = self.line(p, 0);
        let properties = Self::properties(p);
        if properties && self.new_line(p, line) {
            // Properties on a line of their own belong to the node below them.
            let column = self.column(p);
            if column > parent || (p.at(DASH) && column >= parent) {
                self.node(p, parent, true);
            }
            return;
        }
        match p.current() {
            DASH => self.block_sequence(p, self.column(p)),
            L_BRACE | L_BRACK => {
                self.flow_collection(p);
            }
            PLAIN => {
                self.plain(p, parent);
            }
            SINGLE_QUOTED | DOUBLE_QUOTED | BLOCK_SCALAR => {
                let m = p.start();
                p.bump();
                m.complete(p, SCALAR);
            }
            ALIAS => {
                let m = p.start();
                p.bump();
                m.complete(p, ALIAS_NODE);
            }
            _ => {}
        }
    }

    fn properties(p: &mut Parser<'_>) -> bool {
        if !(p.at(ANCHOR) || p.at(TAG)) {
            return false;
        }
        let m = p.start();
        while p.at(ANCHOR) || p.at(TAG) {
            p.bump();
        }
        m.complete(p, PROPERTIES);
        true
    }

    /// A plain scalar and the lines that continue it: plain text on later lines indented
    /// more than the parent, that is not itself a key.
    fn plain(&self, p: &mut Parser<'_>, parent: i64) -> CompletedMarker {
        let m = p.start();
        p.bump();
        while p.at(PLAIN) && self.column(p) > parent && !self.at_key(p) {
            p.bump();
        }
        m.complete(p, SCALAR)
    }

    fn block_mapping(&self, p: &mut Parser<'_>, column: i64) {
        let m = p.start();
        let mut first = true;
        loop {
            if !first && (self.column(p) != column || !self.at_key(p) || !p.at_first_on_line()) {
                break;
            }
            let start = p.position();
            self.mapping_entry(p, column);
            first = false;
            if p.position() == start {
                break;
            }
        }
        m.complete(p, BLOCK_MAPPING);
    }

    fn mapping_entry(&self, p: &mut Parser<'_>, column: i64) {
        let m = p.start();
        if p.eat(QUESTION) {
            let key = p.start();
            self.node(p, column, true);
            key.complete(p, KEY);
            if !(p.at(COLON) && self.column(p) == column) {
                m.complete(p, MAPPING_ENTRY);
                return;
            }
        } else if !p.at(COLON) {
            let key = p.start();
            Self::properties(p);
            if Self::at_scalar(p) {
                let k = p.start();
                let kind = if p.at(ALIAS) { ALIAS_NODE } else { SCALAR };
                p.bump();
                k.complete(p, kind);
            }
            key.complete(p, KEY);
        }
        let colon_line = self.line(p, 0);
        if p.eat(COLON) {
            let value = p.start();
            if !self.new_line(p, colon_line) {
                self.node(p, column, true);
            } else if p.at(DASH) && self.column(p) == column {
                // A sequence may stand in the column of its key.
                self.block_sequence(p, column);
            } else {
                self.node(p, column, false);
            }
            value.complete(p, VALUE);
        }
        m.complete(p, MAPPING_ENTRY);
    }

    fn block_sequence(&self, p: &mut Parser<'_>, column: i64) {
        let m = p.start();
        while p.at(DASH) && self.column(p) == column {
            let item = p.start();
            let dash_line = self.line(p, 0);
            p.bump();
            // Content on the dash's line may start at any column.
            let same_line = !self.new_line(p, dash_line);
            self.node(p, column, same_line);
            item.complete(p, SEQUENCE_ITEM);
        }
        m.complete(p, BLOCK_SEQUENCE);
    }

    fn flow_collection(&self, p: &mut Parser<'_>) {
        if !p.enter(MAX_DEPTH) {
            p.error("nesting too deep");
            let m = p.start();
            p.bump();
            m.complete(p, SyntaxKind::ERROR);
            return;
        }
        let mapping = p.at(L_BRACE);
        let close = if mapping { R_BRACE } else { R_BRACK };
        let m = p.start();
        p.bump();
        while !p.at_eof() && !p.at(close) {
            let start = p.position();
            if mapping {
                self.flow_entry(p, MAPPING_ENTRY);
            } else {
                self.flow_entry(p, SEQUENCE_ITEM);
            }
            if !p.eat(COMMA) && !p.at(close) {
                if p.at(R_BRACE) || p.at(R_BRACK) || p.at(DOC_START) || p.at(DOC_END) {
                    break;
                }
                if p.position() == start {
                    p.error_and_bump("expected `,`", tx0_syntax::TokenSet::EMPTY);
                } else {
                    p.error("expected `,`");
                }
            }
        }
        if !p.eat(close) {
            p.error(if mapping { "expected `}`" } else { "expected `]`" });
        }
        m.complete(p, if mapping { FLOW_MAPPING } else { FLOW_SEQUENCE });
        p.leave();
    }

    /// An entry of a flow collection: a node, or a pair of nodes with a `:` between them.
    fn flow_entry(&self, p: &mut Parser<'_>, kind: SyntaxKind) {
        let m = p.start();
        p.eat(QUESTION);
        if !p.at(COLON) {
            let key = p.start();
            self.flow_node(p);
            if p.at(COLON) || kind == MAPPING_ENTRY {
                key.complete(p, KEY);
            } else {
                key.abandon(p);
            }
        }
        if p.eat(COLON) {
            let value = p.start();
            if !p.at(COMMA) && !p.at(R_BRACE) && !p.at(R_BRACK) {
                self.flow_node(p);
            }
            value.complete(p, VALUE);
        }
        m.complete(p, kind);
    }

    fn flow_node(&self, p: &mut Parser<'_>) {
        Self::properties(p);
        match p.current() {
            L_BRACE | L_BRACK => self.flow_collection(p),
            PLAIN => {
                let m = p.start();
                while p.at(PLAIN) {
                    p.bump();
                }
                m.complete(p, SCALAR);
            }
            SINGLE_QUOTED | DOUBLE_QUOTED => {
                let m = p.start();
                p.bump();
                m.complete(p, SCALAR);
            }
            ALIAS => {
                let m = p.start();
                p.bump();
                m.complete(p, ALIAS_NODE);
            }
            _ => {}
        }
    }
}
