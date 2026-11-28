//! The Python lexer, after "Lexical analysis" in the Python reference.
//!
//! One pass over the bytes. Every byte ends up in a token or a trivia piece; malformed
//! literals keep their extent and get an error, and bytes that start no token become
//! `UNKNOWN` tokens. The source must be UTF-8.
//!
//! Lines become logical lines as in the reference: a line break outside brackets ends the
//! line with a `NEWLINE`, and the indentation of the next line, compared with a stack of
//! open levels, gives `INDENT` or `DEDENT` tokens. These tokens are empty and sit right
//! after the last token of the line, so the line break, comments and indentation are
//! trivia of the token that starts the next line. Blank lines and lines holding only a
//! comment are trivia as a whole.
//!
//! f-strings and t-strings are split as in PEP 701: a start token with the prefix and
//! quotes, literal text, and replacement fields lexed as ordinary tokens between `{` and
//! `}`, up to an end token with the closing quotes. A stack of open brackets and string
//! parts tells which of these the next bytes belong to.
//!
//! An unclosed bracket would turn the rest of the file into one logical line. To keep
//! the damage local, a line inside brackets closes them all if it plainly starts a new
//! statement: if it starts with a keyword that only begins statements, or if it is
//! indented no more than the line where the brackets opened and starts with an operand
//! right after a line that ended with one. Valid code never contains such a line inside
//! brackets.

mod strings;

use tx0_syntax::scan::{ByteSet, blank_run};
use tx0_syntax::{Lexed, SyntaxKind, TriviaClass};

use crate::kind::*;

/// The ASCII bytes of identifiers.
const IDENTIFIER_BYTES: ByteSet = ByteSet::word(b"");

/// Deepest nesting of brackets `CPython` accepts.
const MAX_BRACKETS: usize = 200;

/// Deepest nesting of indented blocks `CPython` accepts.
const MAX_INDENTS: usize = 100;

#[must_use]
pub fn lex(text: &[u8]) -> Lexed {
    let mut lexer = Lexer {
        text,
        pos: 0,
        out: Lexed::new(text),
        indents: vec![Indent { col: 0, alt: 0 }],
        nest: Vec::new(),
        last_end: 0,
        last_kind: NEWLINE,
        first_line: 0,
        in_line: false,
        line_indent: 0,
    };
    lexer.run();
    lexer.out
}

struct Lexer<'a> {
    text: &'a [u8],
    pos: usize,
    out: Lexed,
    /// Indentation of the open blocks, innermost last, above the module level.
    indents: Vec<Indent>,
    /// Open brackets and parts of f-strings, innermost last.
    nest: Vec<Nest>,
    /// End of the last token, where empty tokens are inserted.
    last_end: usize,
    /// Kind of the last token.
    last_kind: SyntaxKind,
    /// Where the first line starts, after a byte order mark.
    first_line: usize,
    /// Whether the current logical line has a token, so that a `NEWLINE` must end it.
    in_line: bool,
    /// Column of the first token of the current logical line.
    line_indent: u32,
}

/// An indentation level. `col` counts a tab as up to the next multiple of eight columns,
/// `alt` as one column; `CPython` requires both comparisons to agree, so that the meaning
/// of the indentation does not depend on the tab size.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Indent {
    col: u32,
    alt: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Nest {
    /// An open bracket, with the byte that closes it.
    Bracket(u8),
    /// The literal text of an f-string or t-string.
    Text(StrMode),
    /// The expression of a replacement field, up to `:` or `}`.
    Field(StrMode),
    /// The format specification of a replacement field, after `:`.
    Spec(StrMode),
}

/// How an f-string or t-string is delimited.
#[derive(Clone, Copy, PartialEq, Eq)]
struct StrMode {
    quote: u8,
    triple: bool,
    raw: bool,
    template: bool,
}

impl StrMode {
    fn kinds(self) -> (SyntaxKind, SyntaxKind) {
        if self.template { (TSTRING_MIDDLE, TSTRING_END) } else { (FSTRING_MIDDLE, FSTRING_END) }
    }
}

impl Lexer<'_> {
    fn run(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.first_line = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        loop {
            match self.nest.last() {
                Some(&Nest::Text(mode)) => {
                    self.string_text(mode);
                    continue;
                }
                Some(&Nest::Spec(mode)) => {
                    self.spec_text(mode);
                    continue;
                }
                _ => {}
            }
            let line_start = self.trivia();
            if let Some(line_start) = line_start
                && !self.nest.is_empty()
                && self.closes_brackets(line_start)
            {
                self.nest.clear();
            }
            if line_start.is_some() && self.nest.is_empty() && self.in_line {
                self.insert(NEWLINE);
                self.in_line = false;
            }
            if self.pos == self.text.len() {
                break;
            }
            if !self.in_line {
                self.indentation(line_start.unwrap_or(self.first_line));
                self.in_line = true;
            }
            let start = self.pos;
            let kind = self.token();
            self.push(kind, start);
        }
        if self.in_line {
            self.insert(NEWLINE);
        }
        for _ in 1..self.indents.len() {
            self.insert(DEDENT);
        }
        self.out.finish(self.text.len());
    }

    fn push(&mut self, kind: SyntaxKind, start: usize) {
        self.out.token(kind, start);
        self.last_end = self.pos;
        self.last_kind = kind;
    }

    fn insert(&mut self, kind: SyntaxKind) {
        self.out.insert(kind, self.last_end);
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.text.get(self.pos + ahead).copied().unwrap_or(0)
    }

    fn error(&mut self, start: usize, end: usize, message: impl Into<String>) {
        self.out.error(start, end, message);
    }

    /// Lexes trivia up to the next token. Returns the start of the last line begun on the
    /// way, if a line ended; line breaks escaped by a backslash do not count.
    fn trivia(&mut self) -> Option<usize> {
        let mut line_start = None;
        while let Some(&byte) = self.text.get(self.pos) {
            let start = self.pos;
            match byte {
                b' ' | b'\t' | b'\x0c' | b'\r' | b'\n' => {
                    loop {
                        self.pos = blank_run(self.text, self.pos);
                        let Some(&byte) = self.text.get(self.pos) else { break };
                        match byte {
                            b'\x0c' => {}
                            b'\r' | b'\n' => line_start = Some(self.pos + 1),
                            _ => break,
                        }
                        self.pos += 1;
                    }
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'#' => {
                    let rest = &self.text[start..];
                    self.pos += rest.iter().position(|&b| b == b'\n' || b == b'\r').unwrap_or(rest.len());
                    let comment = &self.text[start..self.pos];
                    self.check_text(start, self.pos);
                    self.out.trivia(COMMENT, comment_class(comment), start);
                }
                b'\\' if matches!(self.peek(1), b'\n' | b'\r') => {
                    self.pos += if self.text[start + 1..].starts_with(b"\r\n") { 3 } else { 2 };
                    if self.pos == self.text.len() {
                        self.error(start, self.pos, "unexpected end of file after line continuation");
                    }
                    self.out.trivia(CONTINUATION, TriviaClass::Whitespace, start);
                }
                _ => break,
            }
        }
        line_start
    }

    /// Whether the line starting at `line_start` closes the open brackets: it starts with
    /// a keyword that only begins statements, or it is indented no more than the line
    /// where they opened and starts with an operand right after an operand. Brackets
    /// inside a triple-quoted f-string are left alone, since line breaks are part of such
    /// a string.
    fn closes_brackets(&self, line_start: usize) -> bool {
        if self.pos == self.text.len()
            || self.nest.iter().any(|nest| matches!(nest, Nest::Text(mode) if mode.triple))
        {
            return false;
        }
        let rest = &self.text[self.pos..];
        starts_statement_keyword(rest)
            || ends_operand(self.last_kind)
                && starts_operand(rest, self.last_kind)
                && self.columns(line_start).col <= self.line_indent
    }

    /// Indentation from `line_start` up to the current token. Indentation may continue
    /// over line continuations; as in `CPython`, the column of the first backslash is the
    /// indentation then, unless it is in the first column, in which case the columns of
    /// all the lines add up.
    fn columns(&self, line_start: usize) -> Indent {
        let mut indent = Indent { col: 0, alt: 0 };
        let mut backslash = None;
        let mut bytes = self.text[line_start..self.pos].iter();
        while let Some(&byte) = bytes.next() {
            match byte {
                b' ' => {
                    indent.col += 1;
                    indent.alt += 1;
                }
                b'\t' => {
                    indent.col = (indent.col / 8 + 1) * 8;
                    indent.alt += 1;
                }
                b'\x0c' => indent = Indent { col: 0, alt: 0 },
                b'\\' => {
                    backslash = backslash.or(Some(indent.col));
                    if bytes.next() == Some(&b'\r') && bytes.as_slice().first() == Some(&b'\n') {
                        bytes.next();
                    }
                }
                _ => break,
            }
        }
        match backslash {
            Some(col) if col > 0 => Indent { col, alt: col },
            _ => indent,
        }
    }

    /// Compares the indentation of the token that starts a logical line with the open
    /// levels, and inserts `INDENT` or `DEDENT` tokens.
    fn indentation(&mut self, line_start: usize) {
        let indent = self.columns(line_start);
        self.line_indent = indent.col;
        let (start, end) = (line_start, self.pos);
        let top = *self.indents.last().expect("the module level is never popped");
        if indent.col > top.col {
            if indent.alt <= top.alt {
                self.error(start, end, "inconsistent use of tabs and spaces in indentation");
            }
            if self.indents.len() >= MAX_INDENTS {
                self.error(start, end, "too many levels of indentation");
            }
            self.indents.push(indent);
            self.insert(INDENT);
            return;
        }
        while indent.col < self.indents.last().map_or(0, |level| level.col) {
            self.indents.pop();
            self.insert(DEDENT);
        }
        let top = *self.indents.last().expect("the module level is never popped");
        if indent.col != top.col {
            self.error(start, end, "unindent does not match any outer indentation level");
        } else if indent.alt != top.alt {
            self.error(start, end, "inconsistent use of tabs and spaces in indentation");
        }
    }

    fn token(&mut self) -> SyntaxKind {
        let start = self.pos;
        let byte = self.text[start];
        self.pos += 1;
        let next = self.peek(0);
        let (kind, len) = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => return self.identifier(start),
            b'0'..=b'9' => return self.number(start),
            b'.' if next.is_ascii_digit() => return self.number(start),
            b'"' | b'\'' => {
                self.pos = start;
                return self.string_with_prefix(start, strings::Prefix::default());
            }
            0x80.. => return self.non_ascii(start),
            b'(' | b'[' | b'{' => {
                if self.nest.len() == MAX_BRACKETS {
                    self.error(start, start + 1, "too many nested parentheses");
                }
                let (kind, closer) = match byte {
                    b'(' => (L_PAREN, b')'),
                    b'[' => (L_BRACK, b']'),
                    _ => (L_BRACE, b'}'),
                };
                self.nest.push(Nest::Bracket(closer));
                (kind, 1)
            }
            b')' | b']' | b'}' => {
                self.close(byte);
                let kind = match byte {
                    b')' => R_PAREN,
                    b']' => R_BRACK,
                    _ => R_BRACE,
                };
                (kind, 1)
            }
            b':' if matches!(self.nest.last(), Some(Nest::Field(_))) => {
                let Some(Nest::Field(mode)) = self.nest.pop() else { unreachable!() };
                self.nest.push(Nest::Spec(mode));
                (COLON, 1)
            }
            b':' if next == b'=' => (COLON_EQ, 2),
            b':' => (COLON, 1),
            b',' => (COMMA, 1),
            b';' => (SEMICOLON, 1),
            b'~' => (TILDE, 1),
            b'.' if next == b'.' && self.peek(1) == b'.' => (ELLIPSIS, 3),
            b'.' => (DOT, 1),
            b'+' if next == b'=' => (PLUS_EQ, 2),
            b'+' => (PLUS, 1),
            b'-' if next == b'=' => (MINUS_EQ, 2),
            b'-' if next == b'>' => (ARROW, 2),
            b'-' => (MINUS, 1),
            b'*' if next == b'*' && self.peek(1) == b'=' => (STAR_STAR_EQ, 3),
            b'*' if next == b'*' => (STAR_STAR, 2),
            b'*' if next == b'=' => (STAR_EQ, 2),
            b'*' => (STAR, 1),
            b'/' if next == b'/' && self.peek(1) == b'=' => (SLASH_SLASH_EQ, 3),
            b'/' if next == b'/' => (SLASH_SLASH, 2),
            b'/' if next == b'=' => (SLASH_EQ, 2),
            b'/' => (SLASH, 1),
            b'%' if next == b'=' => (PERCENT_EQ, 2),
            b'%' => (PERCENT, 1),
            b'@' if next == b'=' => (AT_EQ, 2),
            b'@' => (AT, 1),
            b'&' if next == b'=' => (AMP_EQ, 2),
            b'&' => (AMP, 1),
            b'|' if next == b'=' => (PIPE_EQ, 2),
            b'|' => (PIPE, 1),
            b'^' if next == b'=' => (CARET_EQ, 2),
            b'^' => (CARET, 1),
            b'<' if next == b'<' && self.peek(1) == b'=' => (SHL_EQ, 3),
            b'<' if next == b'<' => (SHL, 2),
            b'<' if next == b'=' => (LT_EQ, 2),
            b'<' => (LT, 1),
            b'>' if next == b'>' && self.peek(1) == b'=' => (SHR_EQ, 3),
            b'>' if next == b'>' => (SHR, 2),
            b'>' if next == b'=' => (GT_EQ, 2),
            b'>' => (GT, 1),
            b'=' if next == b'=' => (EQ_EQ, 2),
            b'=' => (EQ, 1),
            b'!' if next == b'=' => (BANG_EQ, 2),
            b'!' => (BANG, 1),
            b'\\' => {
                self.error(start, start + 1, "unexpected character after line continuation character");
                (SyntaxKind::UNKNOWN, 1)
            }
            0 => {
                self.error(start, start + 1, "source code cannot contain null bytes");
                (SyntaxKind::UNKNOWN, 1)
            }
            _ => {
                self.error(start, start + 1, format!("invalid character {:?}", char::from(byte)));
                (SyntaxKind::UNKNOWN, 1)
            }
        };
        self.pos = start + len;
        kind
    }

    /// Closes the innermost bracket that `closer` matches, together with any brackets
    /// opened after it. A `}` also ends the replacement field it is in. Closers that match
    /// nothing in the current field or line leave the stack alone; the parser reports them.
    fn close(&mut self, closer: u8) {
        for (index, nest) in self.nest.iter().enumerate().rev() {
            match *nest {
                Nest::Bracket(expected) if expected == closer => {
                    self.nest.truncate(index);
                    return;
                }
                Nest::Bracket(_) => {}
                Nest::Field(_) if closer == b'}' => {
                    self.nest.truncate(index);
                    return;
                }
                _ => return,
            }
        }
    }

    fn identifier(&mut self, start: usize) -> SyntaxKind {
        loop {
            self.pos = IDENTIFIER_BYTES.run(self.text, self.pos);
            if self.peek(0) < 0x80 {
                break;
            }
            match decode(self.text, self.pos) {
                Some((c, len)) if continues_identifier(c) => self.pos += len,
                _ => break,
            }
        }
        let word = &self.text[start..self.pos];
        if matches!(self.peek(0), b'"' | b'\'')
            && let Some(prefix) = strings::Prefix::parse(word)
        {
            return self.string_with_prefix(start, prefix);
        }
        keyword(word).unwrap_or(IDENT)
    }

    /// Bytes from 0x80 on: a letter starts an identifier, anything else is invalid.
    fn non_ascii(&mut self, start: usize) -> SyntaxKind {
        match decode(self.text, start) {
            Some((c, _)) if c.is_alphabetic() => {
                self.pos = start;
                self.identifier(start)
            }
            Some((c, len)) => {
                self.pos = start + len;
                let message = if c.is_whitespace() || c.is_control() || c == '\u{feff}' {
                    format!("invalid non-printable character U+{:04X}", u32::from(c))
                } else {
                    format!("invalid character '{c}' (U+{:04X})", u32::from(c))
                };
                self.error(start, self.pos, message);
                SyntaxKind::UNKNOWN
            }
            None => {
                self.error(start, start + 1, "invalid UTF-8 encoding");
                SyntaxKind::UNKNOWN
            }
        }
    }

    /// Integer, floating-point and imaginary literals. A malformed literal, including one
    /// followed directly by letters, is still one token.
    fn number(&mut self, start: usize) -> SyntaxKind {
        self.pos = start;
        let radix = match (self.peek(0), self.peek(1).to_ascii_lowercase()) {
            (b'0', b'x') => Some((16, "hexadecimal")),
            (b'0', b'o') => Some((8, "octal")),
            (b'0', b'b') => Some((2, "binary")),
            _ => None,
        };
        if let Some((radix, name)) = radix {
            self.pos += 2;
            self.eat(b'_');
            let digits = self.digits(radix);
            if radix < 10 && self.peek(0).is_ascii_digit() {
                let digit = char::from(self.peek(0));
                self.error(self.pos, self.pos + 1, format!("invalid digit '{digit}' in {name} literal"));
                self.skip_word();
            } else if !digits {
                self.skip_word();
                self.error(start, self.pos, format!("invalid {name} literal"));
            } else {
                self.end_of_number(start, name);
            }
            return INT;
        }
        let mut kind = INT;
        let mut valid = true;
        let leading_zero = self.peek(0) == b'0';
        if self.peek(0) != b'.' {
            valid &= self.digits(10);
        }
        let integer_end = self.pos;
        if valid && self.peek(0) == b'.' {
            kind = FLOAT;
            self.pos += 1;
            if self.peek(0).is_ascii_digit() {
                valid &= self.digits(10);
            }
        }
        if valid && matches!(self.peek(0), b'e' | b'E') {
            let exponent = self.pos;
            self.pos += 1;
            if matches!(self.peek(0), b'+' | b'-') {
                self.pos += 1;
            }
            if self.peek(0).is_ascii_digit() {
                kind = FLOAT;
                valid &= self.digits(10);
            } else {
                // `1else` and `1e_` alike: the `e` is not an exponent.
                self.pos = exponent;
            }
        }
        if valid && matches!(self.peek(0), b'j' | b'J') {
            kind = IMAG;
            self.pos += 1;
        }
        if !valid {
            self.skip_word();
            self.error(start, self.pos, "invalid decimal literal");
            return kind;
        }
        if kind == INT
            && leading_zero
            && self.text[start..integer_end].iter().any(|&b| b.is_ascii_digit() && b != b'0')
        {
            self.error(
                start,
                integer_end,
                "leading zeros in decimal integer literals are not permitted; use an 0o prefix for octal integers",
            );
        }
        self.end_of_number(start, "decimal");
        kind
    }

    /// Digits of the radix with single underscores between them. Stops at the first byte
    /// that is neither; returns false if an underscore is not followed by a digit or no
    /// digit was found.
    fn digits(&mut self, radix: u32) -> bool {
        let is_digit = |byte: u8| char::from(byte).is_digit(radix);
        let mut seen = false;
        loop {
            let byte = self.peek(0);
            if is_digit(byte) {
                seen = true;
                self.pos += 1;
            } else if byte == b'_' && seen {
                self.pos += 1;
                if !is_digit(self.peek(0)) {
                    return false;
                }
            } else {
                return seen;
            }
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek(0) == byte;
        if found {
            self.pos += 1;
        }
        found
    }

    /// A number may be followed directly by one of the keywords that can follow an
    /// operand, as in `1if x else y`, but by no other letter.
    fn end_of_number(&mut self, start: usize, name: &str) -> bool {
        const KEYWORDS: [&[u8]; 8] = [b"and", b"else", b"for", b"if", b"in", b"is", b"not", b"or"];
        let rest = &self.text[self.pos..];
        let continues = match rest.first() {
            Some(&byte) if byte >= 0x80 => {
                decode(self.text, self.pos).is_some_and(|(c, _)| c.is_alphanumeric())
            }
            Some(&byte) => byte.is_ascii_alphanumeric() || byte == b'_',
            None => false,
        };
        if !continues || KEYWORDS.iter().any(|keyword| rest.starts_with(keyword)) {
            return true;
        }
        self.skip_word();
        self.error(start, self.pos, format!("invalid {name} literal"));
        false
    }

    fn skip_word(&mut self) {
        while let Some(&byte) = self.text.get(self.pos) {
            if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.' && self.peek(1).is_ascii_digit() {
                self.pos += 1;
            } else if byte >= 0x80
                && let Some((c, len)) = decode(self.text, self.pos)
                && c.is_alphanumeric()
            {
                self.pos += len;
            } else {
                break;
            }
        }
    }

    /// Reports invalid UTF-8 and NUL bytes inside a literal or comment.
    fn check_text(&mut self, start: usize, end: usize) {
        let text = &self.text[start..end];
        if text.is_ascii() && !text.contains(&0) {
            return;
        }
        let mut at = start;
        for chunk in text.utf8_chunks() {
            if let Some(nul) = chunk.valid().bytes().position(|byte| byte == 0) {
                self.error(at + nul, at + nul + 1, "source code cannot contain null bytes");
            }
            at += chunk.valid().len();
            if !chunk.invalid().is_empty() {
                self.error(at, at + chunk.invalid().len(), "invalid UTF-8 encoding");
                at += chunk.invalid().len();
            }
        }
    }
}

/// Approximates the Unicode property `XID_Continue` with what the standard library knows:
/// letters, digits, the common combining marks and the variation selectors.
fn continues_identifier(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(c, '\u{00b7}' | '\u{0387}' | '\u{0300}'..='\u{036f}' | '\u{1ab0}'..='\u{1aff}'
            | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{fe20}'..='\u{fe2f}' | '\u{e0100}'..='\u{e01ef}')
}

/// Whether the text starts with a keyword that begins a statement and cannot appear in an
/// expression.
fn starts_statement_keyword(text: &[u8]) -> bool {
    const KEYWORDS: [&[u8]; 18] = [
        b"assert",
        b"break",
        b"class",
        b"continue",
        b"def",
        b"del",
        b"elif",
        b"except",
        b"finally",
        b"global",
        b"import",
        b"nonlocal",
        b"pass",
        b"raise",
        b"return",
        b"try",
        b"while",
        b"with",
    ];
    let len = text.iter().position(|&b| !(b.is_ascii_alphanumeric() || b == b'_')).unwrap_or(text.len());
    KEYWORDS.contains(&&text[..len])
}

/// Whether a token of this kind can end an operand.
fn ends_operand(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        IDENT
            | INT
            | FLOAT
            | IMAG
            | STRING
            | FSTRING_END
            | TSTRING_END
            | NONE_KW
            | TRUE_KW
            | FALSE_KW
            | ELLIPSIS
            | R_PAREN
            | R_BRACK
            | R_BRACE
    )
}

/// Whether the text starts with a token that can only start an operand, never continue
/// an expression after an operand: a name, a number, a constant or a `{`. A string counts
/// unless `last` is one, since adjacent strings join.
fn starts_operand(text: &[u8], last: SyntaxKind) -> bool {
    let word =
        &text[..text.iter().position(|&b| !(b.is_ascii_alphanumeric() || b == b'_')).unwrap_or(text.len())];
    let string = matches!(text.get(word.len()), Some(b'"' | b'\'')) && strings::Prefix::parse(word).is_some();
    if string {
        return !matches!(last, STRING | FSTRING_END | TSTRING_END);
    }
    match text[0] {
        b'0'..=b'9' | b'{' => true,
        b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
            keyword(word).is_none_or(|kind| matches!(kind, NONE_KW | TRUE_KW | FALSE_KW))
        }
        byte => byte >= 0x80 && decode(text, 0).is_some_and(|(c, _)| c.is_alphabetic()),
    }
}

/// `# type: ignore` tells type checkers to skip a line, or the whole file when it comes
/// first, so it changes what analysis reports. Other comments do not.
fn comment_class(comment: &[u8]) -> TriviaClass {
    let rest = comment[1..].trim_ascii_start();
    let Some(rest) = rest.strip_prefix(b"type:") else { return TriviaClass::Comment };
    let rest = rest.trim_ascii_start();
    match rest.strip_prefix(b"ignore") {
        Some(after) if after.first().is_none_or(|&b| !(b.is_ascii_alphanumeric() || b == b'_')) => {
            TriviaClass::Directive
        }
        _ => TriviaClass::Comment,
    }
}

/// The character starting at `at`, if the bytes there are valid UTF-8.
fn decode(text: &[u8], at: usize) -> Option<(char, usize)> {
    let window = &text[at..text.len().min(at + 4)];
    let valid = window.utf8_chunks().next()?.valid();
    let c = valid.chars().next()?;
    Some((c, c.len_utf8()))
}
