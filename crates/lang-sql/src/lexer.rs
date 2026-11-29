//! The SQL lexer, one pass over the bytes, with the lexical rules of each dialect.
//!
//! Every byte ends up in a token or a trivia piece; malformed literals keep their extent and
//! get an error, and bytes that start no token become `UNKNOWN` tokens. Where dialects
//! disagree the dialect decides: `"a"` is a string in MySQL and a name elsewhere, `[a]` is a
//! name in T-SQL and SQLite and a bracket in PostgreSQL, `#` starts a comment in MySQL and a
//! temporary table name in T-SQL, block comments nest in PostgreSQL and T-SQL.
//!
//! Client scripts mix SQL with commands for the client, and those are recognized at the
//! start of a line: `GO` (T-SQL), `/` (Oracle), `DELIMITER` (MySQL), Oracle client
//! commands such as `PROMPT`, `REM` or `SET ECHO OFF`, psql commands starting with a
//! backslash, and the data lines after `COPY ... FROM stdin`.

use tx0_syntax::{Lexed, SyntaxKind, TriviaClass};

use crate::Dialect;
use crate::kind::*;

/// Lexes a whole text in a dialect.
#[must_use]
pub fn lex(text: &[u8], dialect: Dialect) -> Lexed {
    let mut lexer = Lexer {
        text,
        pos: 0,
        out: Lexed::new(text),
        dialect,
        line_start: true,
        delimiter: None,
        copy: Copy::None,
        body: None,
        depth: 0,
    };
    lexer.run();
    lexer.out
}

/// Where the lexer is in a `COPY ... FROM stdin` statement, whose data follows its `;`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Copy {
    None,
    Started,
    From,
    Stdin,
    Other,
}

struct Lexer<'a> {
    text: &'a [u8],
    pos: usize,
    out: Lexed,
    dialect: Dialect,
    /// Only blanks since the start of the line.
    line_start: bool,
    /// The statement delimiter a MySQL `DELIMITER` command declared, unless it is `;`.
    delimiter: Option<Vec<u8>>,
    copy: Copy,
    /// The closing quote of a dollar-quoted routine body that is being lexed as code, as
    /// its start and length.
    body: Option<(usize, usize)>,
    /// Bodies lexed as code around this lexer, against [`MAX_BODY_NESTING`].
    depth: u32,
}

/// How many dollar-quoted bodies inside one another are lexed as code; deeper ones are
/// strings. Each level is a lexer on the stack and a search for its closing quote.
const MAX_BODY_NESTING: u32 = 8;

impl Lexer<'_> {
    fn run(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        self.tokens();
        self.out.finish(self.text.len());
    }

    fn tokens(&mut self) {
        loop {
            self.trivia();
            if self.pos >= self.text.len() {
                break;
            }
            let start = self.pos;
            let kind = self.token();
            self.out.token(kind, start);
            self.line_start = false;
            self.track_copy(kind, start);
            if let Some((close, len)) = self.body.take() {
                self.code_body(close, len);
            }
        }
    }

    /// Lexes a dollar-quoted body as code, with a lexer that ends at the closing quote, and
    /// then the closing quote.
    fn code_body(&mut self, close: usize, len: usize) {
        let mut inner = Lexer {
            text: &self.text[..close],
            pos: self.pos,
            out: std::mem::take(&mut self.out),
            dialect: self.dialect,
            line_start: false,
            delimiter: None,
            copy: Copy::None,
            body: None,
            depth: self.depth + 1,
        };
        inner.tokens();
        self.out = inner.out;
        self.out.token(DOLLAR_QUOTE, close);
        self.pos = close + len;
    }

    /// Whether a dollar-quoted body from `at` starts like PL/pgSQL or SQL.
    fn starts_like_code(&self, at: usize, close: usize) -> bool {
        let mut at = at;
        loop {
            while at < close && self.text[at].is_ascii_whitespace() {
                at += 1;
            }
            if self.text[at..close].starts_with(b"--") {
                at = self.line_end(at).min(close);
            } else if self.text[at..close].starts_with(b"/*") {
                at = find(b"*/", &self.text[..close], at + 2).map_or(close, |end| end + 2);
            } else {
                break;
            }
        }
        if self.text[at..close].starts_with(b"<<") {
            return true;
        }
        let word: Vec<u8> = self.text[at..close]
            .iter()
            .take_while(|b| b.is_ascii_alphabetic())
            .map(u8::to_ascii_lowercase)
            .collect();
        matches!(
            word.as_slice(),
            b"declare" | b"begin" | b"select" | b"insert" | b"update" | b"delete" | b"with"
        )
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.text.get(self.pos + ahead).copied().unwrap_or(0)
    }

    fn rest_of_line(&self, from: usize) -> &[u8] {
        let end = memchr(b'\n', self.text, from).unwrap_or(self.text.len());
        &self.text[from.min(end)..end]
    }

    fn line_end(&self, from: usize) -> usize {
        memchr(b'\n', self.text, from).unwrap_or(self.text.len())
    }

    fn trivia(&mut self) {
        while let Some(&byte) = self.text.get(self.pos) {
            let start = self.pos;
            match byte {
                b' ' | b'\t' | b'\r' | b'\n' | b'\x0b' | b'\x0c' => {
                    let rest = &self.text[start..];
                    let len = rest
                        .iter()
                        .position(|&b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'\x0b' | b'\x0c'))
                        .unwrap_or(rest.len());
                    if rest[..len].contains(&b'\n') {
                        self.line_start = true;
                    }
                    self.pos += len;
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'-' if self.peek(1) == b'-' => self.line_comment(start),
                b'-' if self.dialect == Dialect::PlSql
                    && self.rest_of_line(start + 1).trim_ascii().is_empty()
                    && start + 1 < self.text.len() =>
                {
                    // The client's line continuation.
                    self.pos = start + 1;
                    self.out.trivia(SCRIPT_COMMAND, TriviaClass::Whitespace, start);
                }
                b'#' if self.dialect == Dialect::MySql => self.line_comment(start),
                b'#' if self.line_start && matches!(self.dialect, Dialect::Sqlite | Dialect::Ansi) => {
                    self.line_comment(start);
                }
                b'/' if self.peek(1) == b'*' => self.block_comment(start),
                b'$' if self.dialect == Dialect::PlSql && self.conditional(start) => {}
                b'\\'
                    if self.dialect == Dialect::Postgres
                        && self.text.get(start + 1).is_some_and(u8::is_ascii_alphabetic) =>
                {
                    // A psql command after a query on the same line, such as `\gset`.
                    self.pos = self.line_end(start);
                    self.out.trivia(SCRIPT_COMMAND, TriviaClass::Directive, start);
                }
                _ if self.line_start && self.script_command(start) => {
                    self.pos = self.line_end(start);
                    self.out.trivia(SCRIPT_COMMAND, TriviaClass::Directive, start);
                }
                _ => break,
            }
        }
    }

    /// PL/SQL's conditional compilation. The text of `$if ... $then` and `$end` is a
    /// directive; the branches after `$elsif` or `$else` are inactive, so that the code
    /// reads as the first branch, the one a parser can take without evaluating anything.
    fn conditional(&mut self, start: usize) -> bool {
        let text = self.text;
        let word = |at: usize| -> Vec<u8> {
            text[at + 1..]
                .iter()
                .take_while(|b| b.is_ascii_alphabetic())
                .map(u8::to_ascii_lowercase)
                .collect()
        };
        let first = word(start);
        let end_of = |at: usize, word: &[u8]| at + 1 + word.len();
        match first.as_slice() {
            b"if" | b"elsif" | b"else" | b"error" => {}
            b"end" => {
                self.pos = end_of(start, &first);
                self.out.trivia(BLOCK_COMMENT, TriviaClass::Directive, start);
                return true;
            }
            _ => return false,
        }
        // Scan to the `$then` of an `$if`, or to the matching `$end` otherwise.
        let mut depth = 0u32;
        let mut at = start + 1 + first.len();
        let end = loop {
            let Some(found) = memchr(b'$', text, at) else { break text.len() };
            let next = word(found);
            at = end_of(found, &next);
            match next.as_slice() {
                b"then" if first == b"if" && depth == 0 => break at,
                b"if" | b"error" => depth += 1,
                b"end" if depth == 0 => break at,
                b"end" => depth -= 1,
                _ => {}
            }
        };
        self.pos = end;
        self.out.trivia(BLOCK_COMMENT, TriviaClass::Directive, start);
        true
    }

    fn line_comment(&mut self, start: usize) {
        self.pos = self.line_end(start);
        self.out.trivia(LINE_COMMENT, TriviaClass::Comment, start);
    }

    fn block_comment(&mut self, start: usize) {
        let nests = matches!(self.dialect, Dialect::Postgres | Dialect::TSql);
        let mut depth = 0u32;
        let mut at = start;
        let end = loop {
            match self.text.get(at..at + 2) {
                Some(b"/*") => {
                    depth += 1;
                    at += 2;
                }
                Some(b"*/") => {
                    depth -= 1;
                    at += 2;
                    if depth == 0 {
                        break Some(at);
                    }
                }
                Some(_) => at += 1,
                None => break None,
            }
            if !nests && depth > 1 {
                depth = 1;
            }
        };
        let end = end.unwrap_or_else(|| {
            self.out.error(start, self.text.len(), "comment not terminated");
            self.text.len()
        });
        self.pos = end;
        self.line_start = false;
        let comment = &self.text[start..end];
        // Optimizer hints and MySQL's versioned comments change what a statement does.
        let class = if comment.starts_with(b"/*+") || comment.starts_with(b"/*!") {
            TriviaClass::Directive
        } else {
            TriviaClass::Comment
        };
        self.out.trivia(BLOCK_COMMENT, class, start);
    }

    /// Whether a line holding a client command starts here: psql's backslash commands, and
    /// the Oracle client's commands, which are not SQL and have their own rules of quoting.
    fn script_command(&self, start: usize) -> bool {
        let byte = self.text[start];
        match self.dialect {
            Dialect::Postgres => byte == b'\\',
            // psql's backslash commands and the dot commands of the SQLite shell.
            Dialect::Ansi | Dialect::Sqlite => {
                byte == b'\\' || byte == b'.' && self.text.get(start + 1).is_some_and(u8::is_ascii_alphabetic)
            }
            Dialect::PlSql => {
                if byte == b'@' {
                    return true;
                }
                let word_len = self.text[start..].iter().take_while(|b| b.is_ascii_alphabetic()).count();
                if word_len == 0 {
                    return false;
                }
                let word = &self.text[start..start + word_len];
                let after = self.text.get(start + word_len).copied().unwrap_or(b'\n');
                if !matches!(after, b' ' | b'\t' | b'\r' | b'\n' | b';') {
                    return false;
                }
                if equals_any(word, ORACLE_CLIENT_COMMANDS) {
                    return true;
                }
                if word.eq_ignore_ascii_case(b"set") {
                    let rest = self.rest_of_line(start + word_len);
                    let option = rest.trim_ascii_start();
                    let option_len = option.iter().take_while(|b| b.is_ascii_alphabetic()).count();
                    return equals_any(&option[..option_len], ORACLE_CLIENT_SETTINGS);
                }
                false
            }
            _ => false,
        }
    }

    /// Keeps track of `COPY ... FROM stdin;`, after which the data lines run up to a line
    /// `\.` and are trivia.
    fn track_copy(&mut self, kind: SyntaxKind, start: usize) {
        if !matches!(self.dialect, Dialect::Postgres | Dialect::Ansi) {
            return;
        }
        let word = &self.text[start..self.pos];
        self.copy = match (self.copy, kind) {
            (Copy::Stdin, SEMICOLON) => {
                let data_start = self.line_end(self.pos);
                let mut at = data_start;
                let end = loop {
                    if at >= self.text.len() {
                        break self.text.len();
                    }
                    let line_end = self.line_end(at + 1);
                    if self.text[at..].starts_with(b"\n\\.") {
                        break self.line_end(at + 1);
                    }
                    at = line_end;
                };
                if end > data_start {
                    self.out.trivia(SCRIPT_COMMAND, TriviaClass::Comment, data_start.min(self.pos));
                    // The data starts after the line of the `;`: the rest of that line is
                    // part of the piece too, which keeps the pieces contiguous.
                    self.pos = end;
                    self.line_start = false;
                }
                Copy::None
            }
            (_, SEMICOLON) => Copy::None,
            (Copy::None, _) if word.eq_ignore_ascii_case(b"copy") => Copy::Started,
            (Copy::None, _) => Copy::Other,
            (Copy::Started, FROM_KW) => Copy::From,
            (Copy::From, _) if word.eq_ignore_ascii_case(b"stdin") => Copy::Stdin,
            (Copy::From, _) => Copy::Started,
            (state, _) => state,
        };
    }

    fn token(&mut self) -> SyntaxKind {
        let start = self.pos;
        if let Some(delimiter) = &self.delimiter
            && self.text[start..].starts_with(delimiter)
        {
            self.pos += delimiter.len();
            return DELIMITER_END;
        }
        let byte = self.text[start];
        let next = self.peek(1);
        self.pos += 1;
        let (kind, len) = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => return self.word(start),
            b'0'..=b'9' => return self.number(start),
            b'.' if next.is_ascii_digit() => return self.number(start),
            b'\'' => return self.string(start, b'\'', self.backslash_escapes()),
            b'"' if self.dialect == Dialect::MySql => return self.string(start, b'"', true),
            b'"' => return self.quoted(start, b'"', b'"'),
            b'`' => return self.quoted(start, b'`', b'`'),
            b'[' if self.bracket_names() => return self.quoted(start, b'[', b']'),
            b'#' if self.dialect == Dialect::TSql => return self.word(start),
            b'#' | b'?' if self.dialect == Dialect::Postgres => return self.operator(start),
            b'@' if self.dialect == Dialect::PlSql || self.dialect == Dialect::Postgres => {
                return self.operator(start);
            }
            b'@' | b'?' => return self.variable(start),
            b'$' => return self.dollar(start),
            b':' if next == b':' => (COLON2, 2),
            b':' if matches!(next, b'\'' | b'"')
                && matches!(self.dialect, Dialect::Postgres | Dialect::Ansi) =>
            {
                // A psql variable interpolated as a literal or a name, `:'name'`.
                self.string(start + 1, next, false);
                return VARIABLE;
            }
            b':' if next == b'=' => (COLON_EQ, 2),
            // `:name` binds a variable, except after a value, as in the slice `a[1:n]`.
            b':' if self.dialect != Dialect::TSql
                && is_word_start(next)
                && !(start > 0
                    && (self.text[start - 1].is_ascii_alphanumeric()
                        || matches!(self.text[start - 1], b'_' | b']' | b')'))) =>
            {
                return self.variable(start);
            }
            b':' => (COLON, 1),
            b'&' if self.dialect == Dialect::PlSql && (is_word_start(next) || next == b'&') => {
                return self.variable(start);
            }
            0x80.. => return self.non_ascii(start),
            b'/' if self.line_start && self.rest_of_line(start + 1).trim_ascii().is_empty() => (SLASH_SEP, 1),
            b'.' if next == b'.' => (DOT2, 2),
            b'.' => (DOT, 1),
            b'(' => (L_PAREN, 1),
            b')' => (R_PAREN, 1),
            b'[' => (L_BRACK, 1),
            b']' => (R_BRACK, 1),
            b'{' => (L_BRACE, 1),
            b'}' => (R_BRACE, 1),
            b',' => (COMMA, 1),
            b';' => (SEMICOLON, 1),
            b'+' | b'-' | b'*' | b'/' | b'<' | b'>' | b'=' | b'~' | b'!' | b'%' | b'^' | b'&' | b'|' => {
                return self.operator(start);
            }
            _ => {
                self.error(start, start + 1, format!("unexpected character {:?}", char::from(byte)));
                (SyntaxKind::UNKNOWN, 1)
            }
        };
        self.pos = start + len;
        kind
    }

    fn error(&mut self, start: usize, end: usize, message: impl Into<String>) {
        self.out.error(start, end, message);
    }

    fn backslash_escapes(&self) -> bool {
        self.dialect == Dialect::MySql
    }

    /// Whether `[` starts a quoted name: in T-SQL and SQLite always, and in the common
    /// core when what follows up to `]` on the same line looks like a name.
    fn bracket_names(&self) -> bool {
        match self.dialect {
            Dialect::TSql | Dialect::Sqlite => true,
            Dialect::Ansi => {
                let rest = self.rest_of_line(self.pos);
                rest.iter().position(|&b| b == b']').is_some_and(|end| {
                    end > 0
                        && rest[..end]
                            .iter()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b' ' | b'$'))
                        && !rest[0].is_ascii_digit()
                })
            }
            _ => false,
        }
    }

    /// A word: a keyword, a name, a prefixed string such as `N'x'`, or a batch command at
    /// the start of a line.
    fn word(&mut self, start: usize) -> SyntaxKind {
        self.pos = start + 1;
        while let Some(&byte) = self.text.get(self.pos) {
            if self.delimiter.as_ref().is_some_and(|d| self.text[self.pos..].starts_with(d)) {
                break;
            }
            if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'#') {
                self.pos += 1;
            } else if byte >= 0x80 {
                match decode(self.text, self.pos) {
                    Some((c, len)) if c.is_alphanumeric() => self.pos += len,
                    _ => break,
                }
            } else {
                break;
            }
        }
        let word = &self.text[start..self.pos];
        if self.peek(0) == b'\'' {
            let prefix = word.to_ascii_lowercase();
            match prefix.as_slice() {
                b"n" | b"b" | b"x" => return self.string(start, b'\'', self.backslash_escapes()),
                b"e" if self.dialect == Dialect::Postgres || self.dialect == Dialect::Ansi => {
                    return self.string(start, b'\'', true);
                }
                b"q" | b"nq" if self.dialect == Dialect::PlSql => return self.oracle_quote(start),
                _ => {}
            }
        }
        if word.eq_ignore_ascii_case(b"u") && self.peek(0) == b'&' && self.peek(1) == b'\'' {
            self.pos += 1;
            return self.string(start, b'\'', false);
        }
        if self.line_start {
            if self.dialect == Dialect::TSql && word.eq_ignore_ascii_case(b"go") {
                let rest = self.rest_of_line(self.pos);
                let rest = rest.split(|&b| b == b'-').next().unwrap_or(rest);
                if rest.iter().all(|b| b.is_ascii_digit() || b.is_ascii_whitespace()) {
                    return GO_SEP;
                }
            }
            if !matches!(self.dialect, Dialect::TSql | Dialect::PlSql)
                && word.eq_ignore_ascii_case(b"delimiter")
                && matches!(self.peek(0), b' ' | b'\t')
            {
                let rest = self.rest_of_line(self.pos);
                let declared = rest.trim_ascii();
                if !declared.is_empty() {
                    let declared = declared.split(u8::is_ascii_whitespace).next().unwrap_or(declared);
                    self.delimiter = (declared != b";").then(|| declared.to_vec());
                    self.pos = self.line_end(self.pos);
                    // A carriage return ends the line, not the command.
                    while self.pos > start && self.text[self.pos - 1] == b'\r' {
                        self.pos -= 1;
                    }
                    return DELIMITER_CMD;
                }
            }
        }
        keyword(word).unwrap_or(IDENT)
    }

    /// Numbers: integers, decimals with a fraction or exponent, and hexadecimal `0x1F`.
    fn number(&mut self, start: usize) -> SyntaxKind {
        self.pos = start;
        if self.text[start] == b'0' && matches!(self.peek(1), b'x' | b'X') && self.peek(2).is_ascii_hexdigit()
        {
            self.pos += 2;
            self.skip_while(|b| b.is_ascii_hexdigit());
            return INT;
        }
        let mut kind = INT;
        self.skip_while(|b| b.is_ascii_digit());
        // `1..10` is a range in PL/SQL, not a decimal followed by a dot.
        if self.peek(0) == b'.' && self.peek(1) != b'.' {
            kind = FLOAT;
            self.pos += 1;
            self.skip_while(|b| b.is_ascii_digit());
        }
        if matches!(self.peek(0), b'e' | b'E')
            && (self.peek(1).is_ascii_digit()
                || matches!(self.peek(1), b'+' | b'-') && self.peek(2).is_ascii_digit())
        {
            kind = FLOAT;
            self.pos += 2;
            self.skip_while(|b| b.is_ascii_digit());
        }
        if self.peek(0).is_ascii_alphabetic() || self.peek(0) == b'_' {
            // `1d`, `2f` in PL/SQL, or a name that starts with digits in MySQL.
            let suffix_start = self.pos;
            self.skip_while(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$');
            if self.dialect == Dialect::MySql && kind == INT {
                return IDENT;
            }
            if !(self.pos - suffix_start == 1 && matches!(self.text[suffix_start], b'd' | b'D' | b'f' | b'F'))
            {
                self.error(start, self.pos, "invalid number");
            }
        }
        kind
    }

    fn skip_while(&mut self, accept: impl Fn(u8) -> bool) {
        while self.pos < self.text.len() && accept(self.text[self.pos]) {
            self.pos += 1;
        }
    }

    /// A string from the quote at or after `start`, with doubled quotes and, where the
    /// dialect has them, backslash escapes.
    fn string(&mut self, start: usize, quote: u8, backslash: bool) -> SyntaxKind {
        let open = self.text[start..].iter().position(|&b| b == quote).map_or(start, |i| start + i);
        let mut at = open + 1;
        loop {
            match self.text.get(at) {
                None => {
                    self.error(start, self.text.len(), "string not terminated");
                    self.pos = self.text.len();
                    return STRING;
                }
                Some(&b) if b == quote => {
                    if self.text.get(at + 1) == Some(&quote) {
                        at += 2;
                    } else {
                        self.pos = at + 1;
                        return STRING;
                    }
                }
                Some(b'\\') if backslash => at += 2,
                Some(_) => {
                    at = memchr2(quote, if backslash { b'\\' } else { quote }, self.text, at)
                        .unwrap_or(self.text.len());
                }
            }
        }
    }

    /// Oracle's `q'[...]'`: the character after the quote opens, its partner closes.
    fn oracle_quote(&mut self, start: usize) -> SyntaxKind {
        let open = self.pos + 1;
        let Some(&delimiter) = self.text.get(open) else {
            self.error(start, self.text.len(), "string not terminated");
            self.pos = self.text.len();
            return STRING;
        };
        let close = match delimiter {
            b'[' => b']',
            b'{' => b'}',
            b'(' => b')',
            b'<' => b'>',
            other => other,
        };
        let mut at = open + 1;
        while at + 1 < self.text.len() {
            if self.text[at] == close && self.text[at + 1] == b'\'' {
                self.pos = at + 2;
                return STRING;
            }
            at += 1;
        }
        self.error(start, self.text.len(), "string not terminated");
        self.pos = self.text.len();
        STRING
    }

    /// A quoted name, with the closing character doubled to stand for itself.
    fn quoted(&mut self, start: usize, _open: u8, close: u8) -> SyntaxKind {
        let mut at = start + 1;
        loop {
            match memchr(close, self.text, at) {
                None => {
                    self.error(start, self.text.len(), "quoted name not terminated");
                    self.pos = self.text.len();
                    return QUOTED_IDENT;
                }
                Some(end) if self.text.get(end + 1) == Some(&close) => at = end + 2,
                Some(end) => {
                    self.pos = end + 1;
                    return QUOTED_IDENT;
                }
            }
        }
    }

    /// `@a`, `@@a`, `:a`, `?`, `?1`, `&a`, `&&a`.
    fn variable(&mut self, start: usize) -> SyntaxKind {
        self.pos = start + 1;
        let sigil = self.text[start];
        if self.peek(0) == sigil && sigil != b'?' && sigil != b':' {
            self.pos += 1;
        }
        if sigil == b'@' && matches!(self.peek(0), b'"' | b'`' | b'\'') {
            // MySQL's `@'name'` and `@"name"`.
            let quote = self.peek(0);
            self.string(self.pos, quote, true);
            return VARIABLE;
        }
        while let Some(&byte) = self.text.get(self.pos) {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'#') {
                self.pos += 1;
            } else if byte >= 0x80 {
                match decode(self.text, self.pos) {
                    Some((c, len)) if c.is_alphanumeric() => self.pos += len,
                    _ => break,
                }
            } else {
                break;
            }
        }
        if sigil == b'&' && self.peek(0) == b'.' {
            // The client ends a substitution variable at a dot, which it drops.
            self.pos += 1;
        }
        if self.pos == start + 1 && sigil == b'@' {
            // A lone `@`.
            return OPERATOR;
        }
        VARIABLE
    }

    /// `$1`, PostgreSQL's dollar quoting `$tag$...$tag$`, or a `$` in a name.
    fn dollar(&mut self, start: usize) -> SyntaxKind {
        if self.dialect == Dialect::TSql
            && (self.peek(0).is_ascii_digit() || self.peek(0) == b'.' && self.peek(1).is_ascii_digit())
        {
            // A money literal, `$20.00`.
            self.skip_while(|b| b.is_ascii_digit() || b == b'.');
            return FLOAT;
        }
        if self.dialect == Dialect::PlSql && self.peek(0) == b'$' {
            // An inquiry directive, `$$PLSQL_LINE`.
            self.pos += 1;
            self.skip_while(|b| b.is_ascii_alphanumeric() || b == b'_');
            return VARIABLE;
        }
        if self.peek(0).is_ascii_digit() {
            self.skip_while(|b| b.is_ascii_digit());
            return VARIABLE;
        }
        if matches!(self.dialect, Dialect::Postgres | Dialect::Ansi) {
            let tag_len = self.text[start + 1..]
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_' || **b >= 0x80)
                .count();
            let tag_end = start + 1 + tag_len;
            let tag_ok = tag_len == 0 || !self.text[start + 1].is_ascii_digit();
            if tag_ok && self.text.get(tag_end) == Some(&b'$') {
                let tag = &self.text[start..=tag_end];
                let body = tag_end + 1;
                let close = find(tag, self.text, body);
                let after_as = self.out.tokens().last().is_some_and(|t| t.kind == AS_KW || t.kind == DO_KW);
                if let Some(at) = close
                    && self.dialect == Dialect::Postgres
                    && after_as
                    && self.depth < MAX_BODY_NESTING
                    && self.starts_like_code(body, at)
                {
                    self.pos = body;
                    self.body = Some((at, tag.len()));
                    return DOLLAR_QUOTE;
                }
                self.pos = if let Some(at) = close {
                    at + tag.len()
                } else {
                    self.error(start, self.text.len(), "dollar-quoted string not terminated");
                    self.text.len()
                };
                return STRING;
            }
        }
        if is_word_start(self.peek(0)) {
            return self.word(start);
        }
        self.error(start, start + 1, "unexpected character '$'");
        SyntaxKind::UNKNOWN
    }

    /// Operators. PostgreSQL lets users define operators, so there any run of operator
    /// characters is one token; elsewhere only the operators of the dialect are.
    fn operator(&mut self, start: usize) -> SyntaxKind {
        let rest = &self.text[start..];
        let len = if self.dialect == Dialect::Postgres {
            postgres_operator_len(rest)
        } else {
            fixed_operator_len(rest, self.dialect)
        };
        self.pos = start + len;
        match &rest[..len] {
            b"+" => PLUS,
            b"-" => MINUS,
            b"*" => STAR,
            b"/" => SLASH,
            b"%" => PERCENT,
            b"^" => CARET,
            b"|" => PIPE,
            b"||" => PIPE2,
            b"&" => AMP,
            b"~" => TILDE,
            b"!" => BANG,
            b"=" => EQ,
            b"==" => EQ2,
            b"<>" | b"!=" => NEQ,
            b"<" => LT,
            b">" => GT,
            b"<=" => LT_EQ,
            b">=" => GT_EQ,
            b"<<" => SHL,
            b">>" => SHR,
            b"->" => ARROW,
            b"->>" => ARROW2,
            b"=>" => FAT_ARROW,
            _ => OPERATOR,
        }
    }

    fn non_ascii(&mut self, start: usize) -> SyntaxKind {
        match decode(self.text, start) {
            Some((c, _)) if c.is_alphabetic() => self.word(start),
            Some((c, len)) => {
                self.pos = start + len;
                // Non-breaking and other Unicode spaces are common in pasted scripts.
                let message = format!("unexpected character U+{:04X} {c:?}", u32::from(c));
                self.error(start, self.pos, message);
                SyntaxKind::UNKNOWN
            }
            None => {
                self.error(start, start + 1, "invalid UTF-8 encoding");
                SyntaxKind::UNKNOWN
            }
        }
    }
}

/// Commands of the Oracle client that take the rest of their line.
const ORACLE_CLIENT_COMMANDS: &[&[u8]] = &[
    b"rem",
    b"remark",
    b"prompt",
    b"pro",
    b"spool",
    b"whenever",
    b"define",
    b"def",
    b"undefine",
    b"undef",
    b"column",
    b"col",
    b"ttitle",
    b"btitle",
    b"accept",
    b"pause",
    b"clear",
    b"show",
    b"connect",
    b"conn",
    b"disconnect",
    b"host",
    b"variable",
    b"var",
    b"print",
    b"start",
    b"break",
    b"compute",
    b"timing",
    b"store",
    b"repheader",
    b"repfooter",
    b"quit",
];

/// Settings of the Oracle client, which `SET` changes for the session of the script.
const ORACLE_CLIENT_SETTINGS: &[&[u8]] = &[
    b"serveroutput",
    b"serverout",
    b"echo",
    b"define",
    b"def",
    b"feedback",
    b"feed",
    b"verify",
    b"ver",
    b"linesize",
    b"lines",
    b"pagesize",
    b"pages",
    b"termout",
    b"term",
    b"heading",
    b"head",
    b"timing",
    b"trimspool",
    b"trimout",
    b"sqlblanklines",
    b"long",
    b"longchunksize",
    b"tab",
    b"wrap",
    b"scan",
    b"escape",
    b"arraysize",
    b"autocommit",
    b"autotrace",
    b"colsep",
    b"concat",
    b"numwidth",
    b"null",
    b"newpage",
    b"sqlprompt",
    b"time",
    b"underline",
    b"recsep",
    b"markup",
    b"errorlogging",
    b"appinfo",
    b"blockterminator",
    b"sqlterminator",
    b"heading",
    b"showmode",
    b"embedded",
    b"flush",
    b"exitcommit",
    b"pause",
];

fn equals_any(word: &[u8], list: &[&[u8]]) -> bool {
    list.iter().any(|w| w.eq_ignore_ascii_case(word))
}

fn is_word_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}

/// Length of a PostgreSQL operator: the longest run of operator characters, without a
/// comment start, and without trailing `+` or `-` unless it holds one of the characters
/// that allow them, as the PostgreSQL documentation describes.
fn postgres_operator_len(rest: &[u8]) -> usize {
    let mut len = 0;
    while let Some(&b) = rest.get(len) {
        if !matches!(
            b,
            b'+' | b'-'
                | b'*'
                | b'/'
                | b'<'
                | b'>'
                | b'='
                | b'~'
                | b'!'
                | b'@'
                | b'#'
                | b'%'
                | b'^'
                | b'&'
                | b'|'
                | b'`'
                | b'?'
        ) {
            break;
        }
        if len > 0 && (rest[len..].starts_with(b"--") || rest[len..].starts_with(b"/*")) {
            break;
        }
        len += 1;
    }
    let special = rest[..len]
        .iter()
        .any(|b| matches!(b, b'~' | b'!' | b'@' | b'#' | b'%' | b'^' | b'&' | b'|' | b'`' | b'?'));
    while len > 1 && !special && matches!(rest[len - 1], b'+' | b'-') {
        len -= 1;
    }
    // `=>` names an argument and is never an operator, but `>=` and friends are.
    len.max(1)
}

/// Length of an operator in the dialects with a fixed set of operators.
fn fixed_operator_len(rest: &[u8], dialect: Dialect) -> usize {
    let two = rest.get(..2).unwrap_or(rest);
    let three = rest.get(..3).unwrap_or(rest);
    if three == b"->>" || three == b"<=>" {
        return 3;
    }
    let pairs: &[&[u8]] =
        &[b"||", b"==", b"<>", b"!=", b"<=", b">=", b"<<", b">>", b"->", b"=>", b"!<", b"!>", b"&&"];
    if pairs.contains(&two) {
        return 2;
    }
    if dialect == Dialect::TSql
        && matches!(two, b"+=" | b"-=" | b"*=" | b"/=" | b"%=" | b"&=" | b"|=" | b"^=")
    {
        return 2;
    }
    1
}

/// The character starting at `at`, if the bytes there are valid UTF-8.
fn decode(text: &[u8], at: usize) -> Option<(char, usize)> {
    let len = match text.get(at)? {
        0x00..=0x7f => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return None,
    };
    let bytes = text.get(at..at + len)?;
    let c = std::str::from_utf8(bytes).ok()?.chars().next()?;
    Some((c, len))
}

/// The first `needle` at or after `from`, eight bytes at a time.
fn memchr(needle: u8, text: &[u8], from: usize) -> Option<usize> {
    const ONES: u64 = u64::from_ne_bytes([0x01; 8]);
    const HIGHS: u64 = u64::from_ne_bytes([0x80; 8]);
    let pattern = ONES * u64::from(needle);
    let rest = text.get(from..)?;
    let (words, tail) = rest.as_chunks::<8>();
    for (index, word) in words.iter().enumerate() {
        let x = u64::from_le_bytes(*word) ^ pattern;
        let zeros = x.wrapping_sub(ONES) & !x & HIGHS;
        if zeros != 0 {
            return Some(from + index * 8 + zeros.trailing_zeros() as usize / 8);
        }
    }
    let base = from + words.len() * 8;
    tail.iter().position(|&b| b == needle).map(|i| base + i)
}

/// The first of two bytes at or after `from`.
fn memchr2(a: u8, b: u8, text: &[u8], from: usize) -> Option<usize> {
    const ONES: u64 = u64::from_ne_bytes([0x01; 8]);
    const HIGHS: u64 = u64::from_ne_bytes([0x80; 8]);
    let (pa, pb) = (ONES * u64::from(a), ONES * u64::from(b));
    let rest = text.get(from..)?;
    let (words, tail) = rest.as_chunks::<8>();
    for (index, word) in words.iter().enumerate() {
        let w = u64::from_le_bytes(*word);
        let (xa, xb) = (w ^ pa, w ^ pb);
        let zeros = (xa.wrapping_sub(ONES) & !xa | xb.wrapping_sub(ONES) & !xb) & HIGHS;
        if zeros != 0 {
            return Some(from + index * 8 + zeros.trailing_zeros() as usize / 8);
        }
    }
    let base = from + words.len() * 8;
    tail.iter().position(|&x| x == a || x == b).map(|i| base + i)
}

/// The first occurrence of `needle` at or after `from`.
fn find(needle: &[u8], text: &[u8], from: usize) -> Option<usize> {
    let first = *needle.first()?;
    let mut at = from;
    while let Some(found) = memchr(first, text, at) {
        if text[found..].starts_with(needle) {
            return Some(found);
        }
        at = found + 1;
    }
    None
}
