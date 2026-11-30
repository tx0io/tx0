//! The lexer, after "Lexical Grammar" in the ECMAScript specification, with TypeScript's
//! extensions and JSX.
//!
//! JavaScript cannot be split into tokens without knowing where expressions start: `/`
//! begins a regular expression where an operand is expected and divides elsewhere, and in
//! JSX dialects `<` begins an element under the same condition. The parser knows, but the
//! tokens are needed before it runs. So the lexer predicts the answer from the tokens before
//! it, keeping a stack of open brackets that remembers what each bracket started: a `)`
//! that closes the head of an `if` lets an operand follow, one that closes a call does not,
//! and likewise for a `}` that closes a block or an object literal. The prediction is right
//! for practically all code; where it is wrong, the parser notices at the first token it
//! cannot use and the file is lexed again with the parser's reading of that token (see
//! [`Relex`]).
//!
//! The same stack tracks template literals, whose `}` resumes the template, and JSX, where
//! text between tags and names with dashes follow rules of their own.
//!
//! Every byte ends up in a token or a trivia piece. Malformed literals keep their extent
//! and get an error, and bytes that start no token become `UNKNOWN` tokens.

mod chars;
mod jsx;
mod literals;
mod unicode;

use std::cmp::Ordering;

use tx0_syntax::scan::{ByteSet, blank_run, find_any3};
use tx0_syntax::{Lexed, SyntaxKind, TriviaClass, scratch};

use self::chars::{decode, is_id_continue, is_id_start, line_break_len, whitespace_len};
use crate::Dialect;
use crate::kind::*;

/// The ASCII bytes of identifiers.
const IDENTIFIER_BYTES: ByteSet = ByteSet::word(b"$");

/// The bytes that can start trivia, or continue it after a space: ASCII whitespace, the
/// `/` of a comment and the lead bytes of other whitespace.
const TRIVIA_START: ByteSet = ByteSet::new(b" \t\n\r\x0b\x0c/", &[(0x80, 0xff)]);

/// A line break comes before the token, in whitespace or inside a comment.
pub(crate) const NEWLINE_BEFORE: u8 = 1;
/// The token follows the previous one without trivia between them.
pub(crate) const JOINED: u8 = 2;
/// A `<` that the lexer read as the start of a JSX element.
pub(crate) const JSX_START: u8 = 4;
/// A template literal piece with an escape sequence that is only valid in tagged templates.
pub(crate) const BAD_ESCAPE: u8 = 8;

/// What the parser needs to know about the tokens beyond what the tree holds. Indices are
/// token indices, EOF included.
#[derive(Debug, Default)]
pub(crate) struct Tokens {
    /// For a `(`, `[` or `{`, the index of the bracket that closes it, if any; `u32::MAX`
    /// for other tokens.
    pub(crate) closers: Vec<u32>,
    /// Whether some bracket is closed by a bracket of another kind or not at all. Valid
    /// programs are always balanced.
    pub(crate) unbalanced: bool,
    /// Whether the file is a module by its syntax: it has `import` or `export` outside any
    /// bracket, or `import.meta`. In a module, `await` at the top level is an operator.
    pub(crate) module: bool,
}

impl Tokens {
    /// Empty tables in buffers the thread kept from the last file.
    fn from_scratch() -> Self {
        Self { closers: scratch::take(), unbalanced: false, module: false }
    }

    /// Gives the buffers back to the thread for the next file.
    pub(crate) fn recycle(self) {
        scratch::give(self.closers);
    }
}

/// A token the parser read differently from the lexer's prediction, identified by its
/// start offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Relex {
    pub(crate) offset: u32,
    pub(crate) reading: Reading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    /// `/` starts a regular expression.
    Regex,
    /// `/` divides.
    Divide,
    /// `<` starts a JSX element.
    Jsx,
    /// `<` is an operator or opens type arguments.
    Angle,
}

/// What an open bracket or construct started, with the index of its first token where
/// brackets are matched.
#[derive(Clone, Copy, Debug)]
enum Context {
    /// `(`; `control` if it opens the head of `if`, `while`, `for` or `with`, after which
    /// a statement and thus an operand may follow.
    Paren {
        open: u32,
        control: bool,
    },
    Bracket {
        open: u32,
    },
    /// `{`; `block` if it opens a block or body rather than an object literal.
    Brace {
        open: u32,
        block: bool,
    },
    /// `${` inside a template literal: the matching `}` resumes the template.
    Template,
    /// `{` inside a JSX element: the matching `}` returns to the element.
    JsxBrace {
        open: u32,
    },
    /// Inside a JSX tag, between `<` and `>`.
    JsxTag(jsx::Tag),
    /// Between the opening and closing tag of a JSX element.
    JsxChildren,
}

/// How the kind of a token decides whether an operand may follow it, see
/// [`Lexer::after_token`].
mod operand {
    pub(super) const NO: u8 = 0;
    pub(super) const YES: u8 = 1;
    /// Yes, except after `.` or `?.`, where the token is a property name.
    pub(super) const UNLESS_AFTER_DOT: u8 = 2;
    /// Decided by the state of the lexer: `)`, `}`, `!` and `of`.
    pub(super) const STATE: u8 = 3;
}

/// For each token kind, how it decides whether an operand may follow it.
static OPERAND_AFTER: [u8; 256] = operand_after();

const fn operand_after() -> [u8; 256] {
    let mut table = [operand::YES; 256];
    let mut raw: u16 = 0;
    while raw < 256 {
        let kind = SyntaxKind::new(raw);
        if CONTEXTUAL_KEYWORDS.contains(kind) {
            table[raw as usize] = operand::NO;
        } else if RESERVED_WORDS.contains(kind) {
            table[raw as usize] = operand::UNLESS_AFTER_DOT;
        }
        raw += 1;
    }
    let no = [
        IDENT,
        PRIVATE_NAME,
        NUMBER,
        BIGINT,
        STRING,
        REGEX,
        NO_SUBST_TEMPLATE,
        TEMPLATE_TAIL,
        R_BRACK,
        PLUS2,
        MINUS2,
        DOT,
        QUESTION_DOT,
        THIS_KW,
        SUPER_KW,
        NULL_KW,
        TRUE_KW,
        FALSE_KW,
    ];
    let mut i = 0;
    while i < no.len() {
        table[no[i].raw() as usize] = operand::NO;
        i += 1;
    }
    table[YIELD_KW.raw() as usize] = operand::UNLESS_AFTER_DOT;
    table[AWAIT_KW.raw() as usize] = operand::UNLESS_AFTER_DOT;
    let state = [R_PAREN, R_BRACE, BANG, OF_KW];
    let mut i = 0;
    while i < state.len() {
        table[state[i].raw() as usize] = operand::STATE;
        i += 1;
    }
    table
}

/// The stack of open brackets and constructs, which also keeps what kind of context is
/// innermost, which the lexer asks before every token.
#[derive(Debug, Default)]
struct Stack {
    items: Vec<Context>,
    top: Top,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Top {
    #[default]
    Code,
    JsxTag,
    JsxChildren,
}

impl Stack {
    fn sync(&mut self) {
        self.top = match self.items.last() {
            Some(Context::JsxTag(_)) => Top::JsxTag,
            Some(Context::JsxChildren) => Top::JsxChildren,
            _ => Top::Code,
        };
    }

    fn push(&mut self, context: Context) {
        self.items.push(context);
        self.sync();
    }

    fn pop(&mut self) -> Option<Context> {
        let context = self.items.pop();
        self.sync();
        context
    }

    fn truncate(&mut self, len: usize) {
        self.items.truncate(len);
        self.sync();
    }

    fn last(&self) -> Option<&Context> {
        self.items.last()
    }

    /// The innermost context, which must keep its variant.
    fn last_mut(&mut self) -> Option<&mut Context> {
        self.items.last_mut()
    }

    fn len(&self) -> usize {
        self.items.len()
    }

    fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn iter(&self) -> std::slice::Iter<'_, Context> {
        self.items.iter()
    }
}

/// Lexes `text`, reading the tokens at the offsets in `relex` as given there. The offsets
/// must be increasing.
pub(crate) fn lex(text: &[u8], dialect: Dialect, relex: &[Relex]) -> (Lexed, Tokens) {
    let mut lexer = Lexer {
        text,
        pos: 0,
        dialect,
        out: Lexed::new(text),
        tokens: Tokens::from_scratch(),
        stack: Stack::default(),
        pairs: scratch::take(),
        relex,
        prev: SyntaxKind::EOF,
        prediction: Prediction { operand_ok: true, closed_lets_operand: true },
        trivia_mark: 0,
        keyword_at_top_level: false,
        amd_module: None,
        generic_signatures: false,
    };
    lexer.run();
    let (closers, count) = (&mut lexer.tokens.closers, lexer.out.tokens().len());
    closers.resize(count, u32::MAX);
    for &(open, close) in &lexer.pairs {
        closers[open as usize] = close;
    }
    scratch::give(lexer.pairs);
    (lexer.out, lexer.tokens)
}

/// What the lexer guesses about the parser's state.
#[derive(Clone, Copy)]
struct Prediction {
    /// Whether an operand may start here, judged from the tokens so far.
    operand_ok: bool,
    /// Whether the bracket closed by the last `)` or `}` lets an operand follow: the head
    /// of an `if` or a block does, a call or an object literal does not.
    closed_lets_operand: bool,
}

struct Lexer<'a> {
    text: &'a [u8],
    pos: usize,
    dialect: Dialect,
    out: Lexed,
    tokens: Tokens,
    stack: Stack,
    /// The index of each bracket that is closed and of the bracket that closes it, which
    /// become [`Tokens::closers`] at the end.
    pairs: Vec<(u32, u32)>,
    /// Corrections from the parser not yet reached.
    relex: &'a [Relex],
    /// The last significant token.
    prev: SyntaxKind,
    prediction: Prediction,
    /// Number of trivia pieces when the last token was pushed.
    trivia_mark: usize,
    /// Whether the last token is `import` or `export` outside any bracket.
    keyword_at_top_level: bool,
    /// Where an `amd-module` directive named the module.
    amd_module: Option<usize>,
    /// Whether `<T>(` starts type parameters rather than an element, see
    /// [`Lexer::type_params_ahead`].
    generic_signatures: bool,
}

impl Lexer<'_> {
    fn run(&mut self) {
        self.start_of_file();
        loop {
            if self.stack.top == Top::JsxChildren {
                if !self.jsx_child() {
                    break;
                }
                continue;
            }
            let newline = self.trivia();
            if self.pos >= self.text.len() {
                break;
            }
            let start = self.pos;
            let mut flags = if newline { NEWLINE_BEFORE } else { 0 };
            let kind = if self.stack.top == Top::JsxTag {
                self.jsx_tag_token(&mut flags)
            } else {
                let kind = self.token(&mut flags, newline);
                self.after_token(kind, newline);
                kind
            };
            self.push(kind, start, flags);
        }
        self.tokens.unbalanced |= self.stack.iter().any(|context| !matches!(context, Context::Template));
        let joined = !self.out.tokens().is_empty() && self.out.trivia_pieces().len() == self.trivia_mark;
        self.out.finish_flagged(self.text.len(), if joined { JOINED } else { 0 });
        self.note_module_syntax(SyntaxKind::EOF);
        self.prev = SyntaxKind::EOF;
    }

    /// A byte order mark and a hashbang line are trivia of the first token.
    fn start_of_file(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        if self.text[self.pos..].starts_with(b"#!") {
            let start = self.pos;
            self.pos = self.line_end(start);
            self.out.trivia(HASHBANG, TriviaClass::Comment, start);
        }
    }

    fn push(&mut self, kind: SyntaxKind, start: usize, mut flags: u8) {
        if !self.out.tokens().is_empty() && self.out.trivia_pieces().len() == self.trivia_mark {
            flags |= JOINED;
        }
        self.out.flagged_token(kind, start, flags);
        self.trivia_mark = self.out.trivia_pieces().len();
        self.note_module_syntax(kind);
        self.prev = kind;
    }

    /// Notes `import` and `export` declarations at the top level and `import.meta`, once the
    /// token of `kind` is pushed. The keyword decides together with the token after it.
    fn note_module_syntax(&mut self, kind: SyntaxKind) {
        // Most tokens neither are nor follow `import`, `export` or `.`, and decide nothing.
        if !matches!(self.prev, IMPORT_KW | EXPORT_KW | DOT) && !matches!(kind, IMPORT_KW | EXPORT_KW) {
            self.keyword_at_top_level = false;
            return;
        }
        // The token of `kind` is pushed already, so the one before `prev` is third from
        // the end.
        let tokens = self.out.tokens();
        // `prev` is the last token pushed, or EOF before the first.
        let declaration = match self.prev {
            IMPORT_KW => self.keyword_at_top_level && !matches!(kind, L_PAREN | DOT),
            EXPORT_KW => self.keyword_at_top_level && kind != AS_KW,
            DOT => {
                kind == IDENT
                    && tokens.len() >= 3
                    && tokens[tokens.len() - 3].kind == IMPORT_KW
                    && tokens
                        .last()
                        .is_some_and(|token| &self.text[token.start as usize..self.pos] == b"meta")
            }
            _ => false,
        };
        self.tokens.module |= declaration;
        self.keyword_at_top_level = matches!(kind, IMPORT_KW | EXPORT_KW) && self.stack.is_empty();
    }

    /// Index of the token about to be pushed.
    #[allow(clippy::cast_possible_truncation)]
    fn next_index(&self) -> u32 {
        // Lexed limits the text, and with it the number of tokens, to 32 bits.
        self.out.tokens().len() as u32
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.text.get(self.pos + ahead).copied().unwrap_or(0)
    }

    fn error(&mut self, start: usize, end: usize, message: impl Into<String>) {
        self.out.error(start, end, message);
    }

    /// End of the line that contains `from`, before its line break.
    fn line_end(&self, from: usize) -> usize {
        let mut at = from;
        // Only these bytes can start a line terminator: LF, CR and the lead byte of U+2028
        // and U+2029.
        while let Some(found) = find_any3([b'\n', b'\r', 0xe2], self.text, at) {
            if line_break_len(self.text, found) > 0 {
                return found;
            }
            at = found + 1;
        }
        self.text.len()
    }

    /// Lexes trivia up to the next token and reports whether it contains a line break.
    fn trivia(&mut self) -> bool {
        // Most often a single space separates tokens.
        let start = self.pos;
        if self.text.get(start) == Some(&b' ')
            && !self.text.get(start + 1).is_some_and(|&b| TRIVIA_START.contains(b))
        {
            self.pos = start + 1;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
            return false;
        }
        // Most often a token follows another without trivia.
        if !self.text.get(start).is_some_and(|&b| TRIVIA_START.contains(b)) {
            return false;
        }
        let mut newline = false;
        while let Some(&byte) = self.text.get(self.pos) {
            let start = self.pos;
            match byte {
                b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c => {
                    self.skip_whitespace(&mut newline);
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'/' if self.peek(1) == b'/' => {
                    self.pos = self.line_end(start);
                    let class = comment_class(&self.text[start..self.pos]);
                    if class == TriviaClass::Directive && self.out.tokens().is_empty() {
                        self.check_directive(start, self.pos);
                    }
                    self.out.trivia(LINE_COMMENT, class, start);
                }
                b'/' if self.peek(1) == b'*' => {
                    if let Some(end) = chars::find_pair(self.text, start + 2, b'*', b'/') {
                        self.pos = end + 2;
                    } else {
                        self.pos = self.text.len();
                        self.error(start, self.pos, "`*/` expected");
                    }
                    let comment = &self.text[start..self.pos];
                    newline |= chars::contains_line_break(comment);
                    self.out.trivia(BLOCK_COMMENT, comment_class(comment), start);
                }
                0x80.. if whitespace_len(self.text, start) > 0 || line_break_len(self.text, start) > 0 => {
                    self.skip_whitespace(&mut newline);
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                _ => break,
            }
        }
        newline
    }

    fn skip_whitespace(&mut self, newline: &mut bool) {
        let text = self.text;
        let mut at = self.pos;
        loop {
            // Most whitespace is ASCII: a run of spaces and tabs, scanned a word at a time
            // when it is long, or a line break. The general checks below handle the rest.
            match text.get(at) {
                Some(b' ' | b'\t') => at = blank_run(text, at),
                Some(b'\n' | b'\r') => {
                    *newline = true;
                    at += 1;
                }
                Some(0x0b | 0x0c) => at += 1,
                Some(0x80..) => {
                    let breaks = line_break_len(text, at);
                    if breaks > 0 {
                        *newline = true;
                        at += breaks;
                        continue;
                    }
                    let blank = whitespace_len(text, at);
                    if blank == 0 {
                        break;
                    }
                    at += blank;
                }
                _ => break,
            }
        }
        self.pos = at;
    }

    /// Lexes one significant token outside JSX. It is inlined into the loop, which saves
    /// about a tenth of the instructions of lexing: a call saves and restores most
    /// registers for every token.
    #[allow(clippy::inline_always)]
    #[inline(always)]
    fn token(&mut self, flags: &mut u8, newline: bool) -> SyntaxKind {
        let start = self.pos;
        let byte = self.text[start];
        self.pos += 1;
        let next = self.peek(0);
        let (kind, len) = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$' | b'\\' => return self.identifier(start),
            0x80.. => return self.non_ascii(start),
            b'0'..=b'9' => return self.number(start),
            b'.' if next.is_ascii_digit() => return self.number(start),
            b'"' | b'\'' => return self.string(start, byte),
            b'`' => return self.template(start, flags),
            b'#' => return self.private_name(start),
            b'/' => return self.slash(start),
            b'<' => return self.angle(start, flags),
            b'}' => return self.close_brace(start, flags),
            b'{' => {
                let block = self.brace_is_block(newline);
                self.stack.push(Context::Brace { open: self.next_index(), block });
                (L_BRACE, 1)
            }
            b'(' => {
                let control = matches!(self.prev, IF_KW | WHILE_KW | FOR_KW | WITH_KW)
                    || self.prev == AWAIT_KW && self.out.tokens().len() >= 2 && self.before_prev() == FOR_KW;
                self.stack.push(Context::Paren { open: self.next_index(), control });
                (L_PAREN, 1)
            }
            b'[' => {
                self.stack.push(Context::Bracket { open: self.next_index() });
                (L_BRACK, 1)
            }
            b')' => {
                self.close_paren_or_bracket(true);
                (R_PAREN, 1)
            }
            b']' => {
                self.close_paren_or_bracket(false);
                (R_BRACK, 1)
            }
            b'.' if next == b'.' && self.peek(1) == b'.' => (DOT3, 3),
            b'.' => (DOT, 1),
            b';' => (SEMICOLON, 1),
            b',' => (COMMA, 1),
            b':' => (COLON, 1),
            b'~' => (TILDE, 1),
            b'@' => (AT, 1),
            b'>' => (GT, 1),
            b'=' if next == b'=' && self.peek(1) == b'=' => (EQ3, 3),
            b'=' if next == b'=' => (EQ2, 2),
            b'=' if next == b'>' => (ARROW, 2),
            b'=' => (EQ, 1),
            b'!' if next == b'=' && self.peek(1) == b'=' => (NEQ2, 3),
            b'!' if next == b'=' => (NEQ, 2),
            b'!' => (BANG, 1),
            b'+' if next == b'+' => (PLUS2, 2),
            b'+' if next == b'=' => (PLUS_EQ, 2),
            b'+' => (PLUS, 1),
            b'-' if next == b'-' => (MINUS2, 2),
            b'-' if next == b'=' => (MINUS_EQ, 2),
            b'-' => (MINUS, 1),
            b'*' if next == b'*' && self.peek(1) == b'=' => (STAR2_EQ, 3),
            b'*' if next == b'*' => (STAR2, 2),
            b'*' if next == b'=' => (STAR_EQ, 2),
            b'*' => (STAR, 1),
            b'%' if next == b'=' => (PERCENT_EQ, 2),
            b'%' => (PERCENT, 1),
            b'^' if next == b'=' => (CARET_EQ, 2),
            b'^' => (CARET, 1),
            b'&' if next == b'&' && self.peek(1) == b'=' => (AMP2_EQ, 3),
            b'&' if next == b'&' => (AMP2, 2),
            b'&' if next == b'=' => (AMP_EQ, 2),
            b'&' => (AMP, 1),
            b'|' if next == b'|' && self.peek(1) == b'=' => (PIPE2_EQ, 3),
            b'|' if next == b'|' => (PIPE2, 2),
            b'|' if next == b'=' => (PIPE_EQ, 2),
            b'|' => (PIPE, 1),
            b'?' if next == b'?' && self.peek(1) == b'=' => (QUESTION2_EQ, 3),
            b'?' if next == b'?' => (QUESTION2, 2),
            // `a?.5:1` is a conditional with the operand `.5`.
            b'?' if next == b'.' && !self.peek(1).is_ascii_digit() => (QUESTION_DOT, 2),
            b'?' => (QUESTION, 1),
            _ => {
                self.error(start, start + 1, "invalid character");
                (SyntaxKind::UNKNOWN, 1)
            }
        };
        self.pos = start + len;
        kind
    }

    fn before_prev(&self) -> SyntaxKind {
        let tokens = self.out.tokens();
        tokens.len().checked_sub(2).map_or(SyntaxKind::EOF, |at| tokens[at].kind)
    }

    /// The reading the parser asked for at `offset`, if any.
    fn relex_at(&mut self, offset: usize) -> Option<Reading> {
        while let Some((first, rest)) = self.relex.split_first() {
            match (first.offset as usize).cmp(&offset) {
                Ordering::Less => self.relex = rest,
                Ordering::Equal => {
                    self.relex = rest;
                    self.generic_signatures |= first.reading == Reading::Angle;
                    return Some(first.reading);
                }
                Ordering::Greater => break,
            }
        }
        None
    }

    fn slash(&mut self, start: usize) -> SyntaxKind {
        let regex = match self.relex_at(start) {
            Some(reading) => reading == Reading::Regex,
            None => self.prediction.operand_ok,
        };
        if regex {
            return self.regex(start);
        }
        if self.peek(0) == b'=' {
            self.pos += 1;
            SLASH_EQ
        } else {
            SLASH
        }
    }

    /// `<`: an operator or bracket of type arguments, or the start of a JSX element.
    fn angle(&mut self, start: usize, flags: &mut u8) -> SyntaxKind {
        let jsx = if let Some(reading) = self.relex_at(start) {
            reading == Reading::Jsx
        } else {
            // `<<` and `<=` are operators, whatever comes before them.
            let operator = start > 0 && self.text[start - 1] == b'<' || matches!(self.peek(0), b'<' | b'=');
            self.dialect.jsx && self.prediction.operand_ok && !operator && !self.type_params_ahead()
        };
        if jsx {
            *flags |= JSX_START;
            self.stack.push(Context::JsxTag(jsx::Tag::opening()));
        }
        LT
    }

    /// Whether `<` starts the type parameters of a generic arrow function rather than a JSX
    /// element: `<T,`, `<T =` or `<T extends U`, after an optional `const`, which is the
    /// rule of the TypeScript compiler for JSX dialects. In types, `<T>(` starts the type
    /// parameters of a function type; once the parser has found one where the lexer saw an
    /// element, the lexer reads the rest of the file that way, and the parser asks for an
    /// element where it needs one.
    fn type_params_ahead(&self) -> bool {
        let mut at = chars::skip_trivia(self.text, self.pos);
        let Some(mut word) = chars::word(self.text, at) else { return false };
        if &self.text[at..word] == b"const" {
            at = chars::skip_trivia(self.text, word);
            match chars::word(self.text, at) {
                Some(end) => word = end,
                None => return false,
            }
        }
        let next = chars::skip_trivia(self.text, word);
        let byte = |offset: usize| self.text.get(offset).copied().unwrap_or(0);
        match byte(next) {
            b',' => true,
            b'>' => {
                let open = chars::skip_trivia(self.text, next + 1);
                byte(open) == b'('
                    && (self.generic_signatures || self.dialect.flow && self.arrow_after_parens(open))
            }
            // In Flow, a bound: `<T: Bound>`. A JSX name with a namespace has no space there.
            b':' if self.dialect.flow => byte(next + 1).is_ascii_whitespace(),
            b'=' => !matches!(byte(next + 1), b'=' | b'>'),
            _ => match chars::word(self.text, next) {
                Some(end) if &self.text[next..end] == b"extends" => {
                    let after = chars::skip_trivia(self.text, end);
                    match byte(after) {
                        b'=' => matches!(byte(after + 1), b'=' | b'>'),
                        b'>' => false,
                        b'/' => byte(after + 1) == b'=',
                        _ => true,
                    }
                }
                _ => false,
            },
        }
    }

    /// For Flow's generic arrow functions written `<T>(x: T): T => x` in files with JSX:
    /// whether the parenthesis at `open` is closed, and an arrow or a return type follows,
    /// which a parenthesis in the text of an element, as in `<b>(beta)</b>`, is not. The
    /// scan skips strings and stops at the end of the file or after a few thousand bytes.
    fn arrow_after_parens(&self, open: usize) -> bool {
        let mut depth = 0usize;
        let mut at = open;
        let end = self.text.len().min(open + 4096);
        while at < end {
            match self.text[at] {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        let next = chars::skip_trivia(self.text, at + 1);
                        let rest = self.text.get(next..).unwrap_or_default();
                        return rest.starts_with(b"=>") || rest.starts_with(b":");
                    }
                }
                quote @ (b'"' | b'\'' | b'`') => {
                    at += 1;
                    while at < end && self.text[at] != quote && self.text[at] != b'\n' {
                        at += if self.text[at] == b'\\' { 2 } else { 1 };
                    }
                }
                _ => {}
            }
            at += 1;
        }
        false
    }

    fn close_brace(&mut self, start: usize, flags: &mut u8) -> SyntaxKind {
        // A `}` closes the innermost brace; parentheses and brackets left open inside it
        // are abandoned.
        while let Some(Context::Paren { .. } | Context::Bracket { .. }) = self.stack.last() {
            self.stack.pop();
            self.tokens.unbalanced = true;
        }
        let index = self.next_index();
        match self.stack.pop() {
            Some(Context::Template) => return self.template_continuation(start, flags),
            Some(Context::Brace { open, block }) => {
                self.pairs.push((open, index));
                self.prediction.closed_lets_operand = block;
            }
            Some(Context::JsxBrace { open }) => {
                self.pairs.push((open, index));
            }
            Some(context) => {
                self.stack.push(context);
                self.tokens.unbalanced = true;
                self.prediction.closed_lets_operand = true;
            }
            None => {
                self.tokens.unbalanced = true;
                self.prediction.closed_lets_operand = true;
            }
        }
        R_BRACE
    }

    fn close_paren_or_bracket(&mut self, paren: bool) {
        let index = self.next_index();
        let matching = |context: &Context| match context {
            Context::Paren { .. } => paren,
            Context::Bracket { .. } => !paren,
            _ => false,
        };
        // One unclosed bracket of the other kind is skipped, as in `f(a[0)`.
        let depth = self.stack.len();
        let found = match self.stack.last() {
            Some(context) if matching(context) => Some(depth - 1),
            Some(Context::Paren { .. } | Context::Bracket { .. })
                if depth >= 2 && matching(&self.stack.items[depth - 2]) =>
            {
                Some(depth - 2)
            }
            _ => None,
        };
        let Some(at) = found else {
            self.tokens.unbalanced = true;
            self.prediction.closed_lets_operand = false;
            return;
        };
        if at != depth - 1 {
            self.tokens.unbalanced = true;
        }
        let context = self.stack.items[at];
        self.stack.truncate(at);
        match context {
            Context::Paren { open, control } => {
                self.pairs.push((open, index));
                self.prediction.closed_lets_operand = control;
            }
            Context::Bracket { open } => self.pairs.push((open, index)),
            _ => unreachable!("only brackets match"),
        }
    }

    /// Whether a `{` here opens a block or body rather than an object literal. Only what
    /// follows the matching `}` depends on it, so an occasional wrong guess, such as for a
    /// type literal, costs nothing.
    fn brace_is_block(&self, newline: bool) -> bool {
        let in_block = matches!(self.stack.last(), None | Some(Context::Brace { block: true, .. }));
        match self.prev {
            R_PAREN
            | ARROW
            | SEMICOLON
            | R_BRACE
            | GT
            | ELSE_KW
            | DO_KW
            | TRY_KW
            | CATCH_KW
            | FINALLY_KW
            | SyntaxKind::EOF => true,
            L_BRACE | COLON => in_block,
            RETURN_KW | YIELD_KW => newline,
            _ => !self.prediction.operand_ok,
        }
    }

    /// Updates the prediction of whether an operand may follow.
    fn after_token(&mut self, kind: SyntaxKind, newline: bool) {
        let rule = OPERAND_AFTER.get(usize::from(kind.raw())).copied().unwrap_or(operand::YES);
        self.prediction.operand_ok = match rule {
            operand::NO => false,
            operand::YES => true,
            operand::UNLESS_AFTER_DOT => !matches!(self.prev, DOT | QUESTION_DOT),
            _ => match kind {
                R_PAREN | R_BRACE => self.prediction.closed_lets_operand,
                // `x!` is a non-null assertion, after which an operator follows, where an
                // operand ended before it on the same line; otherwise `!` is a prefix operator.
                BANG => self.prediction.operand_ok || newline,
                _ => matches!(self.stack.last(), Some(Context::Paren { control: true, .. })),
            },
        };
    }

    fn identifier(&mut self, start: usize) -> SyntaxKind {
        self.pos = start;
        let mut escaped = false;
        loop {
            self.pos = IDENTIFIER_BYTES.run(self.text, self.pos);
            match self.peek(0) {
                b'\\' => {
                    escaped = true;
                    let at = self.pos;
                    match chars::identifier_escape(self.text, at) {
                        Some((c, len)) if (if at == start { is_id_start(c) } else { is_id_continue(c) }) => {
                            self.pos += len;
                        }
                        Some((_, len)) => {
                            self.pos += len;
                            self.error(at, self.pos, "invalid character in identifier");
                        }
                        None => {
                            self.pos += 1;
                            self.error(at, self.pos, "invalid Unicode escape sequence");
                        }
                    }
                }
                0x80.. => match decode(self.text, self.pos) {
                    Some((c, len)) if is_id_continue(c) => self.pos += len,
                    _ => break,
                },
                _ => break,
            }
        }
        let word = &self.text[start..self.pos];
        if !escaped {
            return keyword(word).unwrap_or(IDENT);
        }
        if let Some(kind) = keyword(&chars::unescape_identifier(word))
            && RESERVED_WORDS.contains(kind)
        {
            self.error(start, self.pos, "keywords cannot contain escape characters");
        }
        IDENT
    }

    /// Bytes from 0x80 on outside trivia: a letter starts an identifier, anything else is
    /// invalid.
    fn non_ascii(&mut self, start: usize) -> SyntaxKind {
        match decode(self.text, start) {
            Some((c, _)) if is_id_start(c) => self.identifier(start),
            Some((_, len)) => {
                self.pos = start + len;
                self.error(start, self.pos, "invalid character");
                SyntaxKind::UNKNOWN
            }
            None => {
                self.pos = start + 1;
                self.error(start, self.pos, "invalid UTF-8 encoding");
                SyntaxKind::UNKNOWN
            }
        }
    }

    fn private_name(&mut self, start: usize) -> SyntaxKind {
        let rest = start + 1;
        let starts_name = match self.text.get(rest) {
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$' | b'\\') => true,
            Some(0x80..) => decode(self.text, rest).is_some_and(|(c, _)| is_id_start(c)),
            _ => false,
        };
        if starts_name {
            self.identifier(rest);
            return PRIVATE_NAME;
        }
        if self.peek(0) == b'!' {
            self.error(start, start + 2, "`#!` can only be used at the start of a file");
        } else {
            self.error(start, start + 1, "invalid character");
        }
        SyntaxKind::UNKNOWN
    }
}

impl Lexer<'_> {
    /// Checks a triple-slash directive at the start of the file, `/// <name attr="v" />`,
    /// as far as the TypeScript compiler checks it while parsing: a `reference` needs a
    /// `path`, `types` or `lib`, or `no-default-lib="true"`, and only one `amd-module` may
    /// give a name.
    fn check_directive(&mut self, start: usize, end: usize) {
        let comment = &self.text[start..end];
        let rest = comment[3..].trim_ascii_start();
        let Some(tag) = rest.strip_prefix(b"<") else { return };
        let name_len = tag.iter().position(u8::is_ascii_whitespace).unwrap_or(tag.len());
        if name_len == tag.len() || !tag.windows(2).any(|pair| pair == b"/>") {
            return;
        }
        let name = tag[..name_len].to_ascii_lowercase();
        let present =
            |attribute: &[u8]| directive_attribute(comment, attribute).is_some_and(|value| !value.is_empty());
        if name == b"reference" {
            let no_default_lib =
                directive_attribute(comment, b"no-default-lib").as_deref() == Some(b"true".as_slice());
            if !no_default_lib && !present(b"types") && !present(b"lib") && !present(b"path") {
                self.error(start, end, "invalid `reference` directive syntax");
            }
        } else if name == b"amd-module" && present(b"name") {
            if self.amd_module.is_some() {
                self.error(start, end, "an AMD module cannot have multiple name assignments");
            }
            self.amd_module = Some(start);
        }
    }
}

/// The value of `name="value"` or `name='value'` in a directive comment, with whitespace
/// before the name, ignoring case in the name.
fn directive_attribute(comment: &[u8], name: &[u8]) -> Option<Vec<u8>> {
    for at in 1..comment.len() {
        if !comment[at - 1].is_ascii_whitespace()
            || !comment[at..].get(..name.len()).is_some_and(|found| found.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let rest = comment[at + name.len()..].trim_ascii_start();
        let Some(rest) = rest.strip_prefix(b"=") else { continue };
        let rest = rest.trim_ascii_start();
        let Some(&quote) = rest.first().filter(|&&b| b == b'"' || b == b'\'') else { continue };
        if let Some(len) = rest[1..].iter().position(|&b| b == quote) {
            return Some(rest[1..=len].to_vec());
        }
    }
    None
}

/// Comments that tell tools something: TypeScript's triple-slash directives and
/// `@ts-ignore`-style pragmas, and JSX pragmas.
fn comment_class(comment: &[u8]) -> TriviaClass {
    const PRAGMAS: [&[u8]; 2] = [b"@ts-", b"@jsx"];
    if comment.starts_with(b"///") && comment[3..].trim_ascii_start().starts_with(b"<") {
        return TriviaClass::Directive;
    }
    let body = comment[2..].trim_ascii_start();
    let body = body.strip_prefix(b"*").unwrap_or(body).trim_ascii_start();
    if PRAGMAS.iter().any(|pragma| body.starts_with(pragma)) {
        TriviaClass::Directive
    } else {
        TriviaClass::Comment
    }
}
