//! The Dockerfile lexer, after the Dockerfile reference.
//!
//! One pass over the bytes, line by line. The first word of an instruction is its keyword;
//! the rest are words, except that the arguments of the instructions that take a JSON array
//! are lexed as one when they form a valid array, as Docker does: `RUN [ -f x ]` is a shell
//! command, because it is not valid JSON. The escape character (a backslash, or the one a
//! `# escape=` directive names) before a line break continues the instruction on the next
//! line; comment lines and blank lines inside a continued instruction are trivia. Here-
//! documents (`<<EOF`) take the lines after the instruction up to their delimiter.

use tx0_syntax::{Lexed, SyntaxKind, TriviaClass};

use crate::kind::*;

#[must_use]
pub fn lex(text: &[u8]) -> Lexed {
    let mut lexer = Lexer { text, pos: 0, out: Lexed::new(text), escape: b'\\', dry: false };
    lexer.run();
    lexer.out
}

struct Lexer<'a> {
    text: &'a [u8],
    pos: usize,
    out: Lexed,
    escape: u8,
    /// While set, nothing is emitted: the lexer only finds out whether something lexes.
    dry: bool,
}

/// A here-document announced on an instruction line, read after the line.
struct Heredoc {
    delimiter: Vec<u8>,
    strip_tabs: bool,
}

impl Lexer<'_> {
    fn run(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        self.directives();
        loop {
            self.blank_and_comment_lines();
            if self.pos >= self.text.len() {
                break;
            }
            let start = self.pos;
            let end = self.word_end(start);
            self.out.token(KEYWORD, start);
            self.pos = end;
            let kind = instruction(&self.text[start..end]);
            self.arguments(kind);
        }
        self.out.finish(self.text.len());
    }

    fn peek(&self) -> u8 {
        self.text.get(self.pos).copied().unwrap_or(0)
    }

    fn line_end(&self, from: usize) -> usize {
        self.text[from..].iter().position(|&b| b == b'\n').map_or(self.text.len(), |i| from + i)
    }

    /// Parser directives: `# key=value` lines at the very top of the file.
    fn directives(&mut self) {
        loop {
            let start = self.pos;
            let end = self.line_end(start);
            let line = &self.text[start..end];
            let Some(body) = line.strip_prefix(b"#") else { return };
            let Some((key, value)) =
                body.iter().position(|&b| b == b'=').map(|i| (&body[..i], &body[i + 1..]))
            else {
                return;
            };
            let key = key.trim_ascii().to_ascii_lowercase();
            if !matches!(key.as_slice(), b"syntax" | b"escape" | b"check") {
                return;
            }
            if key == b"escape" && value.trim_ascii() == b"`" {
                self.escape = b'`';
            }
            self.out.trivia(DIRECTIVE, TriviaClass::Directive, start);
            if end < self.text.len() {
                self.out.trivia(WHITESPACE, TriviaClass::Whitespace, end);
            }
            self.pos = (end + 1).min(self.text.len());
            if end >= self.text.len() {
                return;
            }
        }
    }

    /// Whitespace, blank lines and comment lines before an instruction.
    fn blank_and_comment_lines(&mut self) {
        while self.pos < self.text.len() {
            let start = self.pos;
            let spaces =
                self.text[start..].iter().take_while(|&&b| matches!(b, b' ' | b'\t' | b'\r' | b'\n')).count();
            if spaces > 0 {
                self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                self.pos += spaces;
                continue;
            }
            if self.peek() == b'#' {
                self.out.trivia(COMMENT, TriviaClass::Comment, start);
                self.pos = self.line_end(start);
                continue;
            }
            break;
        }
    }

    /// Whether the escape character at `at` ends its line, which continues the instruction.
    fn continuation_at(&self, at: usize) -> bool {
        self.text.get(at) == Some(&self.escape)
            && self.text[at + 1..]
                .iter()
                .take_while(|&&b| b != b'\n')
                .all(|&b| matches!(b, b' ' | b'\t' | b'\r'))
    }

    /// Spaces, continuations, and the comment and blank lines after a continuation.
    fn inline_trivia(&mut self) {
        loop {
            let start = self.pos;
            let spaces = self.text[start..].iter().take_while(|&&b| matches!(b, b' ' | b'\t')).count();
            if spaces > 0 {
                self.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                self.pos += spaces;
                continue;
            }
            if self.peek() == b'\r' && self.text.get(self.pos + 1) != Some(&b'\n') {
                self.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                self.pos += 1;
                continue;
            }
            if !self.continuation_at(start) {
                return;
            }
            self.trivia(CONTINUATION, TriviaClass::Whitespace, start);
            self.pos = (self.line_end(start) + 1).min(self.text.len());
            // Comment lines and blank lines inside a continued instruction.
            loop {
                let line = self.pos;
                let indent =
                    self.text[line..].iter().take_while(|&&b| matches!(b, b' ' | b'\t' | b'\r')).count();
                let at = line + indent;
                if at < self.text.len() && self.text[at] == b'#' {
                    if indent > 0 {
                        self.trivia(WHITESPACE, TriviaClass::Whitespace, line);
                    }
                    self.trivia(COMMENT, TriviaClass::Comment, at);
                    let end = self.line_end(at);
                    if end < self.text.len() {
                        self.trivia(WHITESPACE, TriviaClass::Whitespace, end);
                    }
                    self.pos = (end + 1).min(self.text.len());
                } else if at < self.text.len() && self.text[at] == b'\n' {
                    self.trivia(WHITESPACE, TriviaClass::Whitespace, line);
                    self.pos = at + 1;
                } else {
                    break;
                }
            }
        }
    }

    /// The end of the word at `from`. Quotes and escaped characters are part of a word.
    fn word_end(&self, from: usize) -> usize {
        let mut i = from;
        while i < self.text.len() {
            let b = self.text[i];
            match b {
                b' ' | b'\t' | b'\n' => break,
                b'\r' if self.text.get(i + 1) == Some(&b'\n') => break,
                _ if b == self.escape => {
                    if self.continuation_at(i) {
                        break;
                    }
                    // Docker continues every line whose last character is the escape
                    // character, also after another one: `a \\` continues, with `a \` as
                    // the word.
                    if self.text.get(i + 1) == Some(&self.escape) && self.continuation_at(i + 1) {
                        i += 1;
                        break;
                    }
                    i += if self.text.get(i + 1).is_some_and(|&n| n != b'\n') { 2 } else { 1 };
                }
                b'"' | b'\'' => {
                    // The closing quote is looked for up to the end of the line, which is not
                    // searched for first: many quotes on one long line would scan it each.
                    let mut j = i + 1;
                    let mut closed = None;
                    while j < self.text.len() && self.text[j] != b'\n' {
                        if self.text[j] == b && !(b == b'"' && self.text[j - 1] == self.escape && j - 1 > i) {
                            closed = Some(j);
                            break;
                        }
                        j += 1;
                    }
                    i = closed.map_or(i + 1, |c| c + 1);
                }
                _ => i += 1,
            }
        }
        i.max(from + usize::from(from < self.text.len() && i == from))
    }

    fn arguments(&mut self, mut kind: SyntaxKind) {
        let mut heredocs = Vec::new();
        let mut at_start = true;
        let mut exec_allowed = takes_exec_form(kind);
        loop {
            self.inline_trivia();
            let start = self.pos;
            if start >= self.text.len() {
                // A zero-width line break ends the last instruction of a file without one.
                self.out.token(NEWLINE, start);
                return;
            }
            let b = self.text[start];
            if b == b'\n' || (b == b'\r' && self.text.get(start + 1) == Some(&b'\n')) {
                if b == b'\r' {
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                    self.pos += 1;
                }
                self.out.token(NEWLINE, self.pos);
                self.pos += 1;
                for heredoc in heredocs {
                    self.heredoc_body(&heredoc);
                }
                return;
            }
            if at_start && exec_allowed && b == b'[' && self.exec_form() {
                at_start = false;
                continue;
            }
            let end = self.word_end(start);
            let word = &self.text[start..end];
            if kind == ONBUILD_INSTR && at_start {
                // The instruction that ONBUILD wraps.
                self.out.token(KEYWORD, start);
                self.pos = end;
                kind = instruction(word);
                exec_allowed = takes_exec_form(kind);
                continue;
            }
            self.out.token(WORD, start);
            self.pos = end;
            if let Some(heredoc) = heredoc_marker(word) {
                heredocs.push(heredoc);
            }
            if at_start && word.starts_with(b"--") {
                continue;
            }
            if at_start && kind == HEALTHCHECK_INSTR && word.eq_ignore_ascii_case(b"CMD") {
                exec_allowed = true;
                continue;
            }
            at_start = false;
        }
    }

    /// Lexes a JSON array of strings at the current position, if there is one that ends the
    /// instruction. Emits nothing otherwise.
    fn exec_form(&mut self) -> bool {
        let start = self.pos;
        self.dry = true;
        let valid = self.exec_form_tokens();
        self.dry = false;
        self.pos = start;
        valid && self.exec_form_tokens()
    }

    fn exec_form_tokens(&mut self) -> bool {
        let mut expect_string = true;
        let mut first = true;
        self.token(L_BRACK, self.pos);
        self.pos += 1;
        loop {
            self.inline_trivia();
            let start = self.pos;
            match self.text.get(start) {
                Some(b']') if first || !expect_string => {
                    self.token(R_BRACK, start);
                    self.pos += 1;
                    self.inline_trivia();
                    return matches!(self.text.get(self.pos), None | Some(b'\n' | b'\r'));
                }
                Some(b'"') if expect_string => {
                    let mut i = start + 1;
                    while i < self.text.len() && self.text[i] != b'"' && self.text[i] != b'\n' {
                        i += if self.text[i] == b'\\' { 2 } else { 1 };
                    }
                    if self.text.get(i) != Some(&b'"') {
                        return false;
                    }
                    self.token(STRING, start);
                    self.pos = i + 1;
                    expect_string = false;
                    first = false;
                }
                Some(b',') if !expect_string => {
                    self.token(COMMA, start);
                    self.pos += 1;
                    expect_string = true;
                }
                _ => return false,
            }
        }
    }

    fn token(&mut self, kind: SyntaxKind, at: usize) {
        if !self.dry {
            self.out.token(kind, at);
        }
    }

    fn trivia(&mut self, kind: SyntaxKind, class: TriviaClass, at: usize) {
        if !self.dry {
            self.out.trivia(kind, class, at);
        }
    }

    /// The lines of a here-document, up to and with the line of its delimiter.
    fn heredoc_body(&mut self, heredoc: &Heredoc) {
        let start = self.pos;
        if start >= self.text.len() {
            return;
        }
        let mut line = start;
        loop {
            let end = self.line_end(line);
            let mut content = &self.text[line..end];
            content = content.strip_suffix(b"\r").unwrap_or(content);
            if heredoc.strip_tabs {
                let tabs = content.iter().take_while(|&&b| b == b'\t').count();
                content = &content[tabs..];
            }
            if content == heredoc.delimiter.as_slice() {
                self.out.token(HEREDOC_BODY, start);
                self.pos = end;
                if end < self.text.len() {
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, end);
                    self.pos = end + 1;
                }
                return;
            }
            if end >= self.text.len() {
                self.out.token(HEREDOC_BODY, start);
                self.out.error(start, end, "the here-document has no end");
                self.pos = end;
                return;
            }
            line = end + 1;
        }
    }
}

/// The delimiter of a here-document marker such as `<<EOF`, `<<-EOT` or `<<"END"`.
fn heredoc_marker(word: &[u8]) -> Option<Heredoc> {
    let rest = word.strip_prefix(b"<<")?;
    let (strip_tabs, rest) = match rest.strip_prefix(b"-") {
        Some(rest) => (true, rest),
        None => (false, rest),
    };
    let rest = rest
        .strip_prefix(b"\"")
        .and_then(|r| r.strip_suffix(b"\""))
        .or_else(|| rest.strip_prefix(b"'").and_then(|r| r.strip_suffix(b"'")))
        .unwrap_or(rest);
    let name_len = rest.iter().take_while(|b| b.is_ascii_alphanumeric() || **b == b'_').count();
    if name_len == 0 || !rest[0].is_ascii_alphabetic() && rest[0] != b'_' {
        return None;
    }
    Some(Heredoc { delimiter: rest[..name_len].to_vec(), strip_tabs })
}
