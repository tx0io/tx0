//! The grammar: recursive descent over the grammar tokens, with precedence climbing for
//! binary expressions, following C++23 and the GNU extensions, in file mode: macros are
//! not expanded, their definitions are not known, and neither are the declarations in
//! headers.
//!
//! **Directives** are handled as in C: the grammar does not see their tokens, and each
//! directive lands, as a node, in the node that is open when the next grammar token is
//! consumed.
//!
//! **What names are.** C++ cannot be parsed without knowing which names are types and
//! which are templates: `T * x;` declares or multiplies, `a < b > c;` declares `c` or
//! compares twice, and `T x(U());` declares a function or a variable. In file mode the
//! parser keeps a table of the names the file declares, without regard to scopes:
//!
//! - *types*: classes, structs, unions and enums, `typedef` and `using` aliases, and the
//!   type parameters of templates, together with common names of the standard library;
//! - *templates*: names declared after `template <...>`, names followed by template
//!   arguments where only a type can stand, and a list of common templates of the standard
//!   library, LLVM, Abseil and Folly;
//! - *values*: variables, parameters and functions declared without `template`.
//!
//! Where the table does not decide, the parser goes by shape, as [`lookahead`] and
//! [`names`] document. In short: `<` after a name opens template arguments if a `>` closes
//! it at the same bracket level, nothing between them reads only as an expression (such as
//! `&&`, `==` or `=`), and the token after the `>` can follow a template name but not a
//! comparison operand, such as `(`, `::`, `{`, `;` or another name; where a type must
//! stand, the shape alone decides. A statement declares something if it starts with a type
//! that is followed by a declarator: a name, or `*`, `&` or `&&` and then a name and what
//! can end a declarator. In a declaration inside a function, parentheses after the
//! declarator are a parameter list if they are empty or start with what can only be a
//! type, and arguments of a constructor otherwise; outside functions, they are parameters
//! unless they hold literals, operators or names the file declared as values. `T x();`
//! declares a function, as the standard says.
//!
//! **Macros.** As in C, a name among specifiers that cannot be the declarator is a
//! `MACRO_SPECIFIER`, a name or a call that stands alone where a declaration could is a
//! `MACRO_INVOCATION`, and a call followed by a statement is a `MACRO_STMT`.
//!
//! **Recovery** is that of C: lists stop at closing brackets and at tokens that end the
//! enclosing construct, unexpected tokens go into ERROR nodes, and when the lexer found the
//! brackets unbalanced, a block also ends at a line that starts left of the line that
//! opened it, or with a token that starts a declaration at the first column. Nesting deeper
//! than [`MAX_DEPTH`] becomes an ERROR node.

mod decls;
mod directives;
mod exprs;
mod lookahead;
mod names;
mod stmts;
mod types;

use std::cell::Cell;
use std::collections::HashSet;
use std::hash::{BuildHasherDefault, Hasher};

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind, TokenSet};

use crate::kind::*;
use crate::lexer::{LINE_START, NEWLINE_BEFORE, Tokens};

/// Nesting limit for declarations, statements, expressions and types.
const MAX_DEPTH: u32 = 1024;

/// Parses a whole file. Returns the number of token kinds looked at by the grammar.
pub(crate) fn translation_unit(p: &mut Parser<'_>, text: &[u8], tokens: &Tokens) -> u64 {
    let angles = names::match_angles(&tokens.kinds);
    let mut p = P {
        inner: p,
        text,
        tokens,
        angles,
        pos: 0,
        scanned: Cell::new(0),
        types: names::KNOWN_TYPES.into_iter().collect(),
        templates: names::KNOWN_TEMPLATES.into_iter().collect(),
        values: Names::default(),
        concepts: names::KNOWN_CONCEPTS.into_iter().collect(),
        classes: Vec::new(),
        templated: false,
        templated_class: false,
        no_gt: false,
        no_brace: false,
        macro_params: false,
        in_asm: false,
        in_function: 0,
    };
    decls::translation_unit(&mut p);
    p.scanned.get()
}

/// The parser with C++'s extras, see the module documentation.
#[allow(clippy::struct_excessive_bools, reason = "independent states of the grammar")]
pub(crate) struct P<'p, 't> {
    inner: &'p mut Parser<'t>,
    text: &'p [u8],
    tokens: &'p Tokens,
    /// For each `<` among the grammar tokens, the `>` that would close it as template
    /// arguments, see [`names::match_angles`].
    angles: Vec<u32>,
    /// The current grammar token.
    pos: usize,
    /// Token kinds looked at, for the tests of linear time.
    scanned: Cell<u64>,
    /// Names declared as types, templates and values so far, see the module
    /// documentation. Only membership is asked, so the order of the sets never shows.
    types: Names<'p>,
    templates: Names<'p>,
    values: Names<'p>,
    /// Names declared as concepts, which can constrain template parameters.
    concepts: Names<'p>,
    /// The names of the classes whose bodies are open, innermost last, for constructors.
    classes: Vec<&'p [u8]>,
    /// The next declaration follows `template <...>`: the names it declares are templates.
    templated: bool,
    /// The same, for the class being declared, if any.
    templated_class: bool,
    /// In template arguments, where `>` closes the list rather than comparing.
    no_gt: bool,
    /// In a requires clause, where `{` starts the function body rather than a braced
    /// initializer after a name.
    no_brace: bool,
    /// The next parameter list belongs to a declaration without a type, which is likely a
    /// macro, as in `static DEFINE_MUTEX(lock);`.
    macro_params: bool,
    /// In the template of an `asm` statement, where macro calls can make strings.
    in_asm: bool,
    /// How many function bodies are open.
    in_function: u32,
}

impl<'p> P<'p, '_> {
    fn pos(&self) -> usize {
        self.pos
    }

    /// The kind of the grammar token at `index`; EOF past the end.
    fn kind_at(&self, index: usize) -> SyntaxKind {
        self.scanned.set(self.scanned.get() + 1);
        self.tokens.kinds.get(index).copied().unwrap_or(SyntaxKind::EOF)
    }

    fn nth(&self, n: usize) -> SyntaxKind {
        self.kind_at(self.pos + n)
    }

    fn current(&self) -> SyntaxKind {
        self.nth(0)
    }

    fn at(&self, kind: SyntaxKind) -> bool {
        self.nth(0) == kind
    }

    fn nth_at(&self, n: usize, kind: SyntaxKind) -> bool {
        self.nth(n) == kind
    }

    fn at_set(&self, set: TokenSet) -> bool {
        set.contains(self.nth(0))
    }

    fn at_eof(&self) -> bool {
        self.at(SyntaxKind::EOF)
    }

    /// The text of the grammar token at `index`; empty past the end.
    fn text_at(&self, index: usize) -> &'p [u8] {
        match (self.tokens.starts.get(index), self.tokens.ends.get(index)) {
            (Some(&start), Some(&end)) => &self.text[start as usize..end as usize],
            _ => &[],
        }
    }

    fn current_text(&self) -> &'p [u8] {
        self.text_at(self.pos)
    }

    /// Whether the grammar token at `index` is the identifier `word`.
    fn is_word(&self, index: usize, word: &[u8]) -> bool {
        self.kind_at(index) == IDENT && self.text_at(index) == word
    }

    /// Whether the grammar token at `index` follows the one before it without space.
    fn joined(&self, index: usize) -> bool {
        index > 0
            && matches!(
                (self.tokens.ends.get(index - 1), self.tokens.starts.get(index)),
                (Some(end), Some(start)) if end == start
            )
    }

    /// The grammar token closing the bracket at `index`, if the lexer found one.
    fn closer(&self, index: usize) -> Option<usize> {
        let closer = self.tokens.closers.get(index).copied().unwrap_or(u32::MAX);
        (closer != u32::MAX).then_some(closer as usize)
    }

    /// Whether a line break or a directive lies before the grammar token at `index`.
    fn newline_before(&self, index: usize) -> bool {
        self.tokens.line_flags.get(index).is_some_and(|flags| flags & NEWLINE_BEFORE != 0)
    }

    /// Whether the grammar token at `index` starts at the first column.
    fn line_start(&self, index: usize) -> bool {
        self.tokens.line_flags.get(index).is_some_and(|flags| flags & LINE_START != 0)
    }

    /// Indentation of the line that contains the grammar token at `index`, up to a bound.
    /// Tabs count as eight columns.
    fn indent(&self, index: usize) -> u32 {
        const LIMIT: usize = 256;
        let offset = self.tokens.starts.get(index).map_or(self.text.len(), |&start| start as usize);
        let line = &self.text[offset.saturating_sub(LIMIT)..offset];
        let start = line.iter().rposition(|&b| b == b'\n' || b == b'\r').map_or(0, |at| at + 1);
        line[start..]
            .iter()
            .take_while(|&&b| b == b' ' || b == b'\t')
            .map(|&b| if b == b'\t' { 8 } else { 1 })
            .sum()
    }

    /// Whether the grammar token at `index` is the first on its line.
    fn first_on_line(&self, index: usize) -> bool {
        self.newline_before(index) || index == 0
    }

    /// Parses the directives before the current grammar token, into the open node.
    fn flush(&mut self) {
        let target = self.tokens.view[self.pos.min(self.tokens.view.len() - 1)] as usize;
        while self.inner.position() < target {
            directives::directive(self);
        }
    }

    fn bump(&mut self) {
        if self.at_eof() {
            return;
        }
        self.flush();
        self.inner.bump();
        self.pos += 1;
    }

    /// Consumes `n` tokens.
    fn bump_n(&mut self, n: usize) {
        for _ in 0..n {
            self.bump();
        }
    }

    fn eat(&mut self, kind: SyntaxKind) -> bool {
        let found = self.at(kind);
        if found {
            self.bump();
        }
        found
    }

    fn expect(&mut self, kind: SyntaxKind) -> bool {
        let found = self.eat(kind);
        if !found && !self.at(SyntaxKind::UNKNOWN) {
            self.inner.expect(kind);
        }
        found
    }

    /// Reports an error at the current token, unless it is an invalid character, which
    /// the lexer reported.
    fn error(&mut self, message: &str) {
        if !self.at(SyntaxKind::UNKNOWN) {
            self.inner.error(message);
        }
    }

    fn start(&mut self) -> Marker {
        self.flush();
        Marker(self.inner.start())
    }

    /// Wraps the current token in a node of its own.
    fn bump_node(&mut self, kind: SyntaxKind) -> Done {
        let m = self.start();
        self.bump();
        m.complete(self, kind)
    }

    /// Enters one level of nesting, or reports the nesting as too deep, wraps the current
    /// token, and everything nested in it, in an ERROR node and returns false.
    fn enter(&mut self) -> bool {
        if self.inner.enter(MAX_DEPTH) {
            return true;
        }
        self.error("nesting is too deep");
        if !self.at_eof() {
            let m = self.start();
            self.skip_nested();
            m.complete(self, SyntaxKind::ERROR);
        }
        false
    }

    fn leave(&mut self) {
        self.inner.leave();
    }

    /// Consumes the current token and, if it opens a bracket, everything up to where the
    /// nesting returns to this level, or the end of the file, without trusting the lexer's
    /// matching.
    fn skip_nested(&mut self) {
        let mut depth = 0usize;
        loop {
            match self.current() {
                L_PAREN | L_BRACK | L_BRACE => depth += 1,
                R_PAREN | R_BRACK | R_BRACE => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
            if depth == 0 || self.at_eof() {
                return;
            }
        }
    }

    /// Consumes the current token and, if it opens a bracket, everything up to the matching
    /// closer, as the lexer matched them.
    fn skip_balanced(&mut self) {
        let closer = self.closer(self.pos);
        self.bump();
        if let Some(closer) = closer {
            while self.pos <= closer && !self.at_eof() {
                self.bump();
            }
        }
    }

    /// Wraps the current token in an ERROR node, together with everything up to its
    /// matching closer if it opens a bracket.
    fn skip_into_error(&mut self) {
        if self.at_eof() {
            return;
        }
        let m = self.start();
        self.skip_balanced();
        m.complete(self, SyntaxKind::ERROR);
    }

    /// Reports an error at the current token and, unless it is in `recovery` or ends the
    /// file, consumes it into an ERROR node.
    fn error_and_skip(&mut self, message: &str, recovery: TokenSet) {
        self.error(message);
        if !self.at_set(recovery) {
            self.skip_into_error();
        }
    }

    /// A `TOKEN_TREE`: a parenthesis and everything up to its closer. Without a closer,
    /// only the parenthesis, and an error.
    fn token_tree(&mut self) {
        let m = self.start();
        if self.closer(self.pos).is_none() {
            self.bump();
            self.error("`)` expected");
        } else {
            self.skip_balanced();
        }
        m.complete(self, TOKEN_TREE);
    }

    /// Whether the current token starts a declaration at the start of a line without
    /// indentation, while the brackets of the file are unbalanced. Such a token ends any
    /// list and any block, where a missing closer is the likely explanation.
    fn at_item_start(&self) -> bool {
        if !self.tokens.unbalanced || !self.line_start(self.pos) {
            return false;
        }
        match self.current() {
            IDENT => !matches!(self.nth(1), COLON | EQ | L_BRACK | DOT | ARROW | PLUS2 | MINUS2 | LT2),
            kind => {
                STORAGE.contains(kind)
                    || TYPE_KEYWORDS.contains(kind)
                    || matches!(
                        kind,
                        STRUCT_KW
                            | UNION_KW
                            | ENUM_KW
                            | CLASS_KW
                            | NAMESPACE_KW
                            | TEMPLATE_KW
                            | USING_KW
                            | STATIC_ASSERT_KW
                            | CONST_KW
                    )
            }
        }
    }

    /// For the members of a brace-delimited list: whether the list should end before the
    /// current token, because the brackets of the file are unbalanced and the token starts
    /// a declaration at the first column, or starts a line left of `indent`.
    fn at_block_end(&self, indent: u32) -> bool {
        if !self.tokens.unbalanced {
            return false;
        }
        if self.at_item_start() {
            return true;
        }
        self.first_on_line(self.pos) && !self.at(R_BRACE) && self.indent(self.pos) < indent
    }

    /// Tokens at which a list gives up, because they belong to an enclosing construct:
    /// closers, and keywords that start statements.
    fn at_list_stop(&self) -> bool {
        const STOP: TokenSet = TokenSet::new(&[
            R_PAREN,
            R_BRACK,
            R_BRACE,
            SEMICOLON,
            IF_KW,
            FOR_KW,
            WHILE_KW,
            DO_KW,
            RETURN_KW,
            ELSE_KW,
            BREAK_KW,
            CONTINUE_KW,
            CASE_KW,
            SWITCH_KW,
            GOTO_KW,
            TYPEDEF_KW,
            TRY_KW,
            CATCH_KW,
        ]);
        self.at_set(STOP) || self.at_eof() || self.at_item_start()
    }

    /// The kind of the last grammar token consumed.
    fn prev_kind(&self) -> SyntaxKind {
        self.pos.checked_sub(1).map_or(SyntaxKind::EOF, |at| self.kind_at(at))
    }

    /// Whether the braces at `open` hold statements rather than initializers: a `;` or a
    /// keyword that starts a statement stands at their top level, as in the block a macro
    /// takes in `SCOPE_EXIT { close(fd); };`.
    fn braces_hold_statements(&self, open: usize) -> bool {
        let Some(closer) = self.closer(open) else { return false };
        let mut at = open + 1;
        while at < closer {
            match self.kind_at(at) {
                L_PAREN | L_BRACK | L_BRACE => at = self.closer(at).unwrap_or(closer),
                SEMICOLON | RETURN_KW | IF_KW | FOR_KW | WHILE_KW | DO_KW | SWITCH_KW | TRY_KW | BREAK_KW
                | CONTINUE_KW | GOTO_KW | CO_RETURN_KW => return true,
                _ => {}
            }
            at += 1;
        }
        false
    }

    /// Records the name at `index` as a type.
    fn add_type(&mut self, index: usize) {
        let name = self.text_at(index);
        self.types.insert(name);
    }

    /// Records the name at `index` as a template.
    fn add_template(&mut self, index: usize) {
        let name = self.text_at(index);
        self.templates.insert(name);
    }

    /// Records the name at `index` as a value, unless it is known as a type or template.
    fn add_value(&mut self, index: usize) {
        let name = self.text_at(index);
        if !self.types.contains(name) && !self.templates.contains(name) {
            self.values.insert(name);
        }
    }

    /// Runs `f` with `>` comparing again and `{` allowed after names, as inside brackets.
    fn with_gt<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = (std::mem::replace(&mut self.no_gt, false), std::mem::replace(&mut self.no_brace, false));
        let result = f(self);
        (self.no_gt, self.no_brace) = saved;
        result
    }
}

/// A set of names. Only membership is asked, so the order of the set never shows.
type Names<'p> = HashSet<&'p [u8], BuildHasherDefault<NameHasher>>;

/// FNV-1a, which is fast on the short keys that names are.
#[derive(Default)]
struct NameHasher(u64);

impl Hasher for NameHasher {
    fn write(&mut self, bytes: &[u8]) {
        let mut hash = self.0 ^ 0xcbf2_9ce4_8422_2325;
        for &byte in bytes {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        self.0 = hash;
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// A node that has been opened but not finished.
#[must_use]
pub(crate) struct Marker(tx0_syntax::Marker);

impl Marker {
    fn complete(self, p: &mut P<'_, '_>, kind: SyntaxKind) -> Done {
        Done { inner: self.0.complete(p.inner, kind) }
    }

    fn abandon(self, p: &mut P<'_, '_>) {
        self.0.abandon(p.inner);
    }
}

/// A finished node, which can still be wrapped in a new parent.
#[derive(Clone, Copy)]
pub(crate) struct Done {
    inner: CompletedMarker,
}

impl Done {
    fn kind(self) -> SyntaxKind {
        self.inner.kind()
    }

    fn precede(self, p: &mut P<'_, '_>) -> Marker {
        Marker(self.inner.precede(p.inner))
    }
}
