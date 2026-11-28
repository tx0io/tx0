//! The grammar: recursive descent over the grammar tokens, with precedence climbing for
//! binary expressions, following C23 and the GNU extensions, in file mode: macros are not
//! expanded and their definitions are not known.
//!
//! **Directives.** The grammar does not see the tokens of directives. Before it consumes a
//! token or opens a node, the directives before that token are parsed into directive
//! nodes inside the node that is open, see [`directives`]. A directive in the middle of an
//! expression therefore lands in the expression around it, and one between declarations
//! at the top level.
//!
//! **Types.** Whether a name is a type changes how C parses: `T * x;` declares `x` if `T`
//! is a type and multiplies otherwise, and `(T)(x)` casts or calls. The parser knows the
//! names declared with `typedef` earlier in the file, a list of common type names from
//! the standard library and the Linux kernel, and names ending in `_t`. For other names it
//! goes by shape, as listed in [`lookahead`]: two names in a row start a declaration, and
//! so does a name, stars and a name followed by `;`, `=`, `,` or `[`; `(T)` is a cast when
//! an operand follows that could not continue an expression.
//!
//! **Macros.** Shapes that are not plain C, but common where macros are used, are read as
//! what they most likely are:
//!
//! - Among the specifiers of a declaration, a name that cannot be the declarator is a
//!   `MACRO_SPECIFIER`, with its arguments if it has any, or the type if no other type is
//!   there: `static int __init f(void)`, `SQLITE_API int f(void)`, `__printf(1, 2) void
//!   log(...)`, `STACK_OF(X509) *chain`. So are names and calls after a declarator, as in
//!   `int x __read_mostly;` and `f(void) __acquires(lock)`, and names in pointers, as in
//!   `char __user *p`.
//! - A name, with or without arguments, that stands alone where a declaration or a field
//!   could, followed by `;`, `}`, or a line break before the next declaration, is a
//!   `MACRO_INVOCATION`: `EXPORT_SYMBOL(f);`, `PyObject_HEAD`. Followed by a body, it is a
//!   function definition, as in `SYSCALL_DEFINE1(name, int, x) { ... }`. In a declaration
//!   without a type, such as `static DEFINE_MUTEX(lock);`, parameters that cannot be
//!   declarations are `MACRO_ARG`s.
//! - In a block, a call to a name followed by a block, by a statement indented more than
//!   the call's line, or by a statement on the same line takes that statement, as in
//!   `list_for_each_entry(p, head, node) { ... }`; a call or a name without `;` at the end
//!   of its line or before `}` stands alone. Both are `MACRO_STMT`s, and so is a name
//!   followed by a block, as in `SEH_TRY { ... }`. A call may stand for the parenthesized
//!   condition of `if` and `while`, as in `if likely(x)`, and for the `while` of a `do`
//!   statement.
//! - A call to a name takes types as arguments, as in `container_of(p, struct s, member)`,
//!   and arguments of any other shape as `MACRO_ARG`s, as in `CMP(a, <, b)`. Names, and
//!   calls to names, next to string literals concatenate with them, as in `KERN_INFO
//!   "text"` and `"%" PRIu64`. After a call to a name, a parenthesis, a bracket or `++` on
//!   the next line starts the statement the call takes.
//! - In initializers and enums, elements made by macros may follow each other without
//!   commas. A name followed by two parameter lists, or by arguments that are literals,
//!   is a name made by a macro, as in `FN(name)(int a)`.
//!
//! **Recovery.** Lists stop at closing brackets and at tokens that end the enclosing
//! construct; unexpected tokens go into ERROR nodes. When the lexer found the brackets
//! unbalanced, which valid code never is, a block also ends at a line that starts left of
//! the line that opened it, or with a token that starts a declaration at the first column.
//! So a missing `}` damages one function and not the rest of the file. Nesting deeper than
//! [`MAX_DEPTH`] becomes an ERROR node.

mod decls;
mod directives;
mod exprs;
mod lookahead;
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
    let mut p = P {
        inner: p,
        text,
        tokens,
        pos: 0,
        scanned: Cell::new(0),
        typedefs: lookahead::KNOWN_TYPES.into_iter().collect(),
        macro_params: false,
        in_asm: false,
    };
    decls::translation_unit(&mut p);
    p.scanned.get()
}

/// The parser with C's extras, see the module documentation.
pub(crate) struct P<'p, 't> {
    inner: &'p mut Parser<'t>,
    text: &'p [u8],
    tokens: &'p Tokens,
    /// The current grammar token.
    pos: usize,
    /// Token kinds looked at, for the tests of linear time.
    scanned: Cell<u64>,
    /// Names declared with `typedef` so far. Only membership is asked, so the order of the
    /// set never shows.
    typedefs: Names<'p>,
    /// The next parameter list belongs to a declaration without a type, which is likely a
    /// macro, as in `static DEFINE_MUTEX(lock);`: parameters that cannot be declarations
    /// are taken as macro arguments.
    macro_params: bool,
    /// In the template of an `asm` statement, where macro calls can make strings.
    in_asm: bool,
}

impl<'p> P<'p, '_> {
    fn pos(&self) -> usize {
        self.pos
    }

    /// The kind of the grammar token at `index`; EOF past the end.
    fn kind_at(&self, index: usize) -> SyntaxKind {
        #[cfg(debug_assertions)]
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

    /// Indentation of the line that contains the grammar token at `index`: the blanks at
    /// its start, up to a bound, so that the cost per call is constant. Tabs count as eight
    /// columns.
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
    /// the lexer reported. Directives before the token are left where they are, so that
    /// a node that ends at the error does not take them; the error is then reported at
    /// the first of them.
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
    /// nesting returns to this level, or the end of the file. Unlike
    /// [`P::skip_balanced`], this does not trust the lexer's matching, which deep and
    /// broken input defeats.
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
            IDENT => !matches!(self.nth(1), COLON | EQ | L_BRACK | DOT | ARROW | PLUS2 | MINUS2),
            kind => {
                STORAGE.contains(kind)
                    || TYPE_KEYWORDS.contains(kind)
                    || matches!(kind, STRUCT_KW | UNION_KW | ENUM_KW | STATIC_ASSERT_KW | CONST_KW)
            }
        }
    }

    /// For the members of a brace-delimited list: whether the list should end before the
    /// current token, because the brackets of the file are unbalanced and the token starts
    /// a declaration at the first column, or starts a line left of `indent`, the
    /// indentation of the line that opened the list. A `}` at that indentation closes the
    /// list itself.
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
        ]);
        self.at_set(STOP) || self.at_eof() || self.at_item_start()
    }

    /// Records the names declared by a `typedef`.
    fn add_typedef(&mut self, index: usize) {
        let name = self.text_at(index);
        self.typedefs.insert(name);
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
