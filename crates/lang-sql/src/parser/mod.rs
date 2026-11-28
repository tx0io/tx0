//! The SQL grammar: recursive descent over significant tokens, with precedence climbing for
//! expressions, one grammar for all dialects.
//!
//! Most SQL keywords are not reserved, so whether a word is a keyword or a name is decided
//! by position: a name is expected after `FROM`, a keyword is expected after an expression.
//! Words that are keywords only in some dialects, or only in one statement, are matched by
//! their text where the grammar expects them.
//!
//! Statements the grammar does not model become `GENERIC_STMT` nodes over balanced tokens.
//! A statement ends at `;` or a batch separator; in T-SQL, where `;` is optional, also at a
//! keyword that starts a statement as the first word of a line, and in MySQL scripts with a
//! `DELIMITER` command only at the declared delimiter. Recovery: lists stop at closing
//! brackets and at the tokens that end the enclosing construct; unexpected tokens go into
//! ERROR nodes together with the brackets they open. Nesting deeper than [`MAX_DEPTH`]
//! becomes an ERROR node.

mod exprs;
mod procedural;
mod query;
mod stmts;

use tx0_syntax::{CompletedMarker, Marker, Parser, SyntaxKind, TokenSet};

use crate::Dialect;
use crate::kind::*;

/// Nesting limit for statements, queries and expressions.
const MAX_DEPTH: u32 = 512;

/// Tokens that end a statement.
const TERMINATORS: TokenSet =
    TokenSet::new(&[SEMICOLON, GO_SEP, SLASH_SEP, DELIMITER_END, DELIMITER_CMD, DOLLAR_QUOTE]);

/// Keywords that start a statement, which end the statement before them in T-SQL when
/// they are the first word on a line.
const STATEMENT_KEYWORDS: TokenSet = TokenSet::new(&[
    SELECT_KW,
    INSERT_KW,
    UPDATE_KW,
    DELETE_KW,
    MERGE_KW,
    CREATE_KW,
    ALTER_KW,
    DROP_KW,
    DECLARE_KW,
    SET_KW,
    IF_KW,
    ELSE_KW,
    WHILE_KW,
    BEGIN_KW,
    END_KW,
    EXEC_KW,
    EXECUTE_KW,
    PRINT_KW,
    RETURN_KW,
    GRANT_KW,
    REVOKE_KW,
    TRUNCATE_KW,
    USE_KW,
    COMMIT_KW,
    ROLLBACK_KW,
    THROW_KW,
    BREAK_KW,
    CONTINUE_KW,
    GOTO_KW,
    OPEN_KW,
    CLOSE_KW,
    DEALLOCATE_KW,
]);

/// Keywords that are never names, so that a missing name is noticed rather than a clause
/// keyword taken for one.
const RESERVED: TokenSet = TokenSet::new(&[
    SELECT_KW,
    FROM_KW,
    WHERE_KW,
    GROUP_KW,
    HAVING_KW,
    ORDER_KW,
    UNION_KW,
    INTERSECT_KW,
    EXCEPT_KW,
    ON_KW,
    JOIN_KW,
    INNER_KW,
    CROSS_KW,
    INTO_KW,
    WHEN_KW,
    THEN_KW,
    ELSE_KW,
    END_KW,
    AND_KW,
    OR_KW,
    NOT_KW,
    NULL_KW,
    IS_KW,
    IN_KW,
    AS_KW,
    CASE_KW,
    BETWEEN_KW,
    LIKE_KW,
    INSERT_KW,
    UPDATE_KW,
    DELETE_KW,
    CREATE_KW,
    DROP_KW,
    ALTER_KW,
    GRANT_KW,
    REVOKE_KW,
    WITH_KW,
    DISTINCT_KW,
    ALL_KW,
    UNIQUE_KW,
    PRIMARY_KW,
    FOREIGN_KW,
    REFERENCES_KW,
    CONSTRAINT_KW,
    DEFAULT_KW,
    CHECK_KW,
    BEGIN_KW,
    DECLARE_KW,
    ELSIF_KW,
    ELSEIF_KW,
    EXCEPTION_KW,
    LOOP_KW,
    WHILE_KW,
    IF_KW,
    TRUE_KW,
    FALSE_KW,
]);

/// Parses a whole file.
pub(crate) fn source_file(p: &mut Parser<'_>, text: &[u8], starts: &[u32], dialect: Dialect) {
    let mut p = P { inner: p, text, starts, dialect, custom_delimiter: false, body_depth: 0 };
    while !p.at_eof() {
        if p.at(DELIMITER_CMD) {
            let declared = delimiter_of(p.current_text());
            p.custom_delimiter = declared != b";";
            p.bump();
            continue;
        }
        if p.at(GO_SEP) {
            p.bump();
            p.eat(INT);
            continue;
        }
        if p.at_set(TERMINATORS) {
            p.bump();
            continue;
        }
        let before = p.pos();
        statement(&mut p);
        if p.pos() == before {
            error_bump(&mut p, "expected a statement", TokenSet::EMPTY);
        }
    }
}

/// The text after `DELIMITER` on its line.
fn delimiter_of(command: &[u8]) -> &[u8] {
    let rest = command.get(9..).unwrap_or_default().trim_ascii();
    rest.split(u8::is_ascii_whitespace).next().unwrap_or(rest)
}

/// The parser with what SQL needs on top: the text of tokens, the dialect, and whether a
/// MySQL `DELIMITER` command changed what ends a statement.
pub(crate) struct P<'p, 't> {
    inner: &'p mut Parser<'t>,
    text: &'p [u8],
    starts: &'p [u32],
    dialect: Dialect,
    custom_delimiter: bool,
    /// How many procedural bodies enclose the current token. Inside one, `;` ends a
    /// statement even where a `DELIMITER` command declared another delimiter.
    body_depth: u32,
}

impl<'p> P<'p, '_> {
    fn nth(&self, n: usize) -> SyntaxKind {
        self.inner.nth(n)
    }

    fn current(&self) -> SyntaxKind {
        self.inner.nth(0)
    }

    fn at(&self, kind: SyntaxKind) -> bool {
        self.inner.nth(0) == kind
    }

    fn nth_at(&self, n: usize, kind: SyntaxKind) -> bool {
        self.inner.nth(n) == kind
    }

    fn at_set(&self, set: TokenSet) -> bool {
        set.contains(self.inner.nth(0))
    }

    fn at_eof(&self) -> bool {
        self.at(SyntaxKind::EOF)
    }

    fn pos(&self) -> usize {
        self.inner.position()
    }

    fn bump(&mut self) {
        self.inner.bump();
    }

    fn eat(&mut self, kind: SyntaxKind) -> bool {
        self.inner.eat(kind)
    }

    fn expect(&mut self, kind: SyntaxKind) -> bool {
        self.inner.expect(kind)
    }

    fn error(&mut self, message: impl Into<String>) {
        self.inner.error(message);
    }

    fn start(&mut self) -> Marker {
        self.inner.start()
    }

    fn complete(&mut self, marker: Marker, kind: SyntaxKind) -> CompletedMarker {
        marker.complete(self.inner, kind)
    }

    fn precede(&mut self, done: CompletedMarker) -> Marker {
        done.precede(self.inner)
    }

    fn current_text(&self) -> &'p [u8] {
        &self.text[self.inner.current_range().to_range()]
    }

    /// Whether the current token is the first on its line, after blanks and block comments.
    fn first_on_line(&self) -> bool {
        const LIMIT: usize = 512;
        let Some(&start) = self.starts.get(self.pos()) else { return false };
        let mut at = start as usize;
        let floor = at.saturating_sub(LIMIT);
        while at > floor {
            match self.text[at - 1] {
                b' ' | b'\t' | b'\r' => at -= 1,
                b'\n' => return true,
                b'/' if at >= 2 && self.text[at - 2] == b'*' => {
                    // Skip back over a block comment on the same line.
                    let before = &self.text[floor..at - 2];
                    match before.windows(2).rposition(|w| w == b"/*") {
                        Some(open) if !before[open..].contains(&b'\n') => at = floor + open,
                        _ => return false,
                    }
                }
                _ => return false,
            }
        }
        at == 0
    }

    fn tsql(&self) -> bool {
        self.dialect == Dialect::TSql
    }

    fn plsql(&self) -> bool {
        self.dialect == Dialect::PlSql
    }

    /// Whether the token `n` places ahead is the word `word` (lowercase), written in any
    /// case and not quoted.
    fn nth_word(&self, n: usize, word: &[u8]) -> bool {
        let kind = self.nth(n);
        if kind != IDENT && !is_keyword(kind) {
            return false;
        }
        if n == 0 {
            return self.current_text().eq_ignore_ascii_case(word);
        }
        let Some(&start) = self.starts.get(self.pos() + n) else { return false };
        let start = start as usize;
        let end = start + word.len();
        self.text.get(start..end).is_some_and(|t| t.eq_ignore_ascii_case(word))
            && self
                .text
                .get(end)
                .is_none_or(|&b| !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$' | b'#')))
    }

    fn at_word(&self, word: &[u8]) -> bool {
        self.nth_word(0, word)
    }

    fn at_any_word(&self, words: &[&[u8]]) -> bool {
        let kind = self.current();
        (kind == IDENT || is_keyword(kind))
            && words.iter().any(|w| self.current_text().eq_ignore_ascii_case(w))
    }

    fn eat_word(&mut self, word: &[u8]) -> bool {
        let found = self.at_word(word);
        if found {
            self.bump();
        }
        found
    }

    /// Whether the current token ends the statement: `;`, a batch separator, the end of
    /// the file, or, in a MySQL script with its own delimiter, that delimiter.
    fn at_terminator(&self) -> bool {
        let kind = self.current();
        if self.custom_delimiter && self.body_depth == 0 {
            return matches!(kind, DELIMITER_END | DELIMITER_CMD | GO_SEP | SLASH_SEP | DOLLAR_QUOTE)
                || kind == SyntaxKind::EOF;
        }
        TERMINATORS.contains(kind) || kind == SyntaxKind::EOF
    }

    /// Whether a new statement starts here although no `;` ended the last one: in T-SQL, a
    /// statement keyword that is the first word on its line.
    fn at_implicit_end(&self) -> bool {
        self.tsql() && self.at_set(STATEMENT_KEYWORDS) && self.first_on_line()
    }

    /// A name: an identifier, a quoted identifier, or a keyword that is not reserved.
    fn at_name(&self) -> bool {
        let kind = self.current();
        kind == IDENT || kind == QUOTED_IDENT || (is_keyword(kind) && !RESERVED.contains(kind))
    }

    fn nth_name(&self, n: usize) -> bool {
        let kind = self.nth(n);
        kind == IDENT || kind == QUOTED_IDENT || (is_keyword(kind) && !RESERVED.contains(kind))
    }

    /// Consumes a name or reports it missing.
    fn name(&mut self) -> bool {
        if self.at_name() {
            self.bump();
            true
        } else {
            self.error("expected a name");
            false
        }
    }

    /// Consumes `IF EXISTS` or `IF NOT EXISTS`.
    fn if_exists(&mut self) {
        if self.at(IF_KW)
            && (self.nth_at(1, EXISTS_KW) || self.nth_at(1, NOT_KW) && self.nth_at(2, EXISTS_KW))
        {
            self.bump();
            self.eat(NOT_KW);
            self.bump();
        }
    }

    /// Enters one level of nesting, or wraps the current bracketed group in an ERROR node
    /// without descending into it and returns false.
    fn enter(&mut self) -> bool {
        if self.inner.enter(MAX_DEPTH) {
            return true;
        }
        self.error("nesting is too deep");
        skip_into_error(self);
        false
    }

    fn leave(&mut self) {
        self.inner.leave();
    }
}

/// Reports an error and, unless the current token is in `recovery` or ends the statement,
/// wraps it in an ERROR node, together with everything up to its matching closer if it
/// opens a bracket.
fn error_bump(p: &mut P<'_, '_>, message: &str, recovery: TokenSet) {
    if !p.at(SyntaxKind::UNKNOWN) {
        p.error(message);
    }
    if !p.at_set(recovery) {
        skip_into_error(p);
    }
}

/// Wraps the current token in an ERROR node as [`skip_balanced`] consumes it.
fn skip_into_error(p: &mut P<'_, '_>) {
    if !p.at_eof() {
        let error = p.start();
        skip_balanced(p);
        p.complete(error, SyntaxKind::ERROR);
    }
}

/// Consumes the current token and, if it opens a bracket, everything up to the matching
/// closer. Stops early at a closer that does not match and at a statement terminator.
fn skip_balanced(p: &mut P<'_, '_>) {
    let mut closers: Vec<SyntaxKind> = Vec::new();
    loop {
        let kind = p.current();
        match kind {
            L_PAREN => closers.push(R_PAREN),
            L_BRACK => closers.push(R_BRACK),
            L_BRACE => closers.push(R_BRACE),
            R_PAREN | R_BRACK | R_BRACE if !closers.is_empty() => {
                if closers.last() != Some(&kind) {
                    return;
                }
                closers.pop();
            }
            _ => {}
        }
        p.bump();
        if closers.is_empty() || p.at_eof() || p.at_set(TERMINATORS) && !p.at(SEMICOLON) {
            return;
        }
    }
}

/// Consumes balanced tokens up to the end of the statement, leaving the terminator. Stops
/// also at a token in `stop` outside brackets, and, where statements need no terminator,
/// at the start of the next statement.
fn skip_to_end(p: &mut P<'_, '_>, stop: TokenSet) {
    while !p.at_terminator() && !p.at_set(stop) && !p.at_set(CLOSERS) && !p.at_implicit_end() {
        skip_balanced(p);
    }
}

const CLOSERS: TokenSet = TokenSet::new(&[R_PAREN, R_BRACK, R_BRACE]);

/// Parses one statement.
pub(crate) fn statement(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    procedural::statement(p);
    p.leave();
}

/// A statement the grammar does not model: its words and balanced tokens up to its end.
fn generic(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    if !p.at_terminator() && !p.at_set(CLOSERS) {
        skip_balanced(p);
    }
    skip_to_end(p, TokenSet::EMPTY);
    p.complete(m, GENERIC_STMT)
}

/// `'(' name {',' name} ')'`.
fn column_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        if p.at_name() {
            let n = p.start();
            p.bump();
            while p.at(DOT) && p.nth_name(1) {
                p.bump();
                p.bump();
            }
            p.complete(n, NAME_REF);
            // Types in column definition lists, `PERIOD valid_at`, `id WITHOUT OVERLAPS`.
            while !p.at(COMMA) && !p.at(R_PAREN) && !p.at_terminator() {
                skip_balanced(p);
            }
        } else if !p.at(R_PAREN) {
            error_bump(p, "expected a column name", TokenSet::new(&[COMMA, R_PAREN]));
        }
        if !p.eat(COMMA) || p.at_terminator() {
            break;
        }
    }
    p.expect(R_PAREN);
    p.complete(m, COLUMN_LIST);
}

/// A possibly qualified name of a table or another object: `name {'.' name}`, also with
/// T-SQL's `db..name` and Oracle's `name@link`, or a T-SQL table variable.
fn object_name(p: &mut P<'_, '_>) -> bool {
    if !(p.at_name() || p.at(VARIABLE)) {
        p.error("expected a name");
        return false;
    }
    let m = p.start();
    p.bump();
    loop {
        let dotted = (p.at(DOT) || p.at(DOT2)) && p.nth_name(1);
        let linked = p.at(OPERATOR) && p.current_text() == b"@" && p.nth_name(1);
        if dotted || linked {
            p.bump();
            p.bump();
        } else {
            break;
        }
    }
    p.complete(m, OBJECT_NAME);
    true
}
