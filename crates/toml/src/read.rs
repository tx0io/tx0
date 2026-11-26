//! Reading documents: the grammar of lines, key/value pairs, headers and values.

use crate::cursor::Cursor;
use crate::document::Mark;
use crate::error::{Fault, Scan};
use crate::position::Locator;
use crate::tree::{Key, Part, ROOT, Tree, too_deep};
use crate::{Document, Error, ErrorKind, Position, Value, datetime, number};

/// Deepest nesting of tables and arrays that [`parse`] accepts. The top-level table is at
/// depth 0, and every table or array inside a table or array is one deeper.
pub const MAX_DEPTH: usize = 128;

const BOM: &str = "\u{feff}";

/// Reads a TOML 1.0.0 document. A byte order mark at the start is skipped.
///
/// # Errors
///
/// For any input that is not a valid TOML 1.0.0 document, or that nests tables and arrays
/// deeper than [`MAX_DEPTH`].
pub fn parse(text: &str) -> Result<Document, Error> {
    read(text.strip_prefix(BOM).unwrap_or(text))
}

/// Reads a TOML 1.0.0 document from bytes, which must be UTF-8.
///
/// # Errors
///
/// As [`parse`], and for input that is not UTF-8.
pub fn parse_bytes(bytes: &[u8]) -> Result<Document, Error> {
    let bytes = bytes.strip_prefix(BOM.as_bytes()).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => read(text),
        Err(error) => {
            let position = Locator::new(bytes).locate(error.valid_up_to());
            Err(Error::new(ErrorKind::InvalidUtf8, Some(position), "invalid UTF-8".to_owned()))
        }
    }
}

fn read(text: &str) -> Result<Document, Error> {
    let mut parser =
        Parser { cursor: Cursor::new(text), locator: Locator::new(text.as_bytes()), tree: Tree::new() };
    match parser.document() {
        Ok(()) => Ok(parser.tree.finish()),
        Err(fault) => {
            let position = Locator::new(text.as_bytes()).locate(fault.at);
            Err(Error::new(fault.kind, Some(position), fault.message))
        }
    }
}

/// Positions are taken in the order the parser meets them, so the locator only ever moves
/// forward while a document is read.
struct Parser<'a> {
    cursor: Cursor<'a>,
    locator: Locator<'a>,
    tree: Tree,
}

impl Parser<'_> {
    fn position(&mut self) -> Position {
        self.locator.locate(self.cursor.at)
    }

    fn document(&mut self) -> Scan<()> {
        let mut table = ROOT;
        loop {
            self.cursor.spaces();
            match self.cursor.peek() {
                None => return Ok(()),
                Some(b'\n' | b'\r') => {
                    self.cursor.newline()?;
                    continue;
                }
                Some(b'#') => {}
                Some(b'[') => table = self.header()?,
                Some(_) => self.key_value(table)?,
            }
            self.line_end()?;
        }
    }

    /// Spaces and an optional comment up to the end of the line or input.
    fn line_end(&mut self) -> Scan<()> {
        self.cursor.spaces();
        self.cursor.comment()?;
        if self.cursor.newline()? || self.cursor.at_end() {
            return Ok(());
        }
        Err(self.cursor.unexpected("the end of the line"))
    }

    fn key(&mut self) -> Scan<Key> {
        let (parents, (name, offset)) = self.cursor.key()?;
        let mut part =
            |(name, offset): (String, usize)| Part { name, offset, position: self.locator.locate(offset) };
        let parents = parents.into_iter().map(&mut part).collect();
        Ok(Key { parents, last: part((name, offset)) })
    }

    /// `[key]` or `[[key]]`. Returns the table that the following lines fill.
    fn header(&mut self) -> Scan<usize> {
        let offset = self.cursor.at;
        let at = self.position();
        self.cursor.at += 1;
        let array = self.cursor.eat(b'[');
        self.cursor.spaces();
        let key = self.key()?;
        if !self.cursor.eat(b']') || (array && !self.cursor.eat(b']')) {
            return Err(self.cursor.unexpected(if array { "`]]`" } else { "`]`" }));
        }
        if array { self.tree.array_header(&key, offset, at) } else { self.tree.header(&key, offset, at) }
    }

    /// `key = value`, into `table`.
    fn key_value(&mut self, table: usize) -> Scan<()> {
        let key = self.key()?;
        if !self.cursor.eat(b'=') {
            return Err(self.cursor.unexpected("`=` after the key"));
        }
        self.cursor.spaces();
        let (value, mark) = self.value(self.tree.depth(table) + key.parents.len() + 1)?;
        self.tree.insert(table, &key, value, mark)
    }

    /// A value that will sit at `depth`.
    fn value(&mut self, depth: usize) -> Scan<(Value, Mark)> {
        let at = self.position();
        match self.cursor.peek() {
            Some(b'"' | b'\'') => Ok((Value::String(self.cursor.string()?), Mark::leaf(at))),
            Some(b'[') => self.array(depth, at),
            Some(b'{') => self.inline_table(depth, at),
            _ => Ok((self.word()?, Mark::leaf(at))),
        }
    }

    /// A boolean, number or date-time.
    fn word(&mut self) -> Scan<Value> {
        let start = self.cursor.at;
        let word = self.cursor.word();
        // Numbers never have a dash or colon right after their leading digits.
        let digits = word.iter().take_while(|b| b.is_ascii_digit()).count();
        let datetime = digits > 0 && matches!(word.get(digits), Some(b'-' | b':'));
        match word {
            b"true" => Ok(Value::Boolean(true)),
            b"false" => Ok(Value::Boolean(false)),
            _ if datetime => datetime::parse(word).map(Value::Datetime).map_err(|invalid| {
                Fault::new(ErrorKind::InvalidDatetime, start + invalid.at, invalid.message)
            }),
            [b'0'..=b'9' | b'+' | b'-' | b'.', ..] | b"inf" | b"nan" => number::parse(word)
                .map_err(|invalid| Fault::new(invalid.kind, start + invalid.at, invalid.message)),
            [] => Err(self.cursor.unexpected("a value")),
            _ => {
                let message = format!("expected a value, found `{}`", String::from_utf8_lossy(word));
                Err(Fault::new(ErrorKind::UnexpectedCharacter, start, message))
            }
        }
    }

    fn check_depth(&self, depth: usize) -> Scan<()> {
        if depth > MAX_DEPTH {
            return Err(too_deep(self.cursor.at));
        }
        Ok(())
    }

    /// `[a, b, c]`, which may span lines and hold comments.
    fn array(&mut self, depth: usize, at: Position) -> Scan<(Value, Mark)> {
        self.check_depth(depth)?;
        self.cursor.at += 1;
        let (mut items, mut marks) = (Vec::new(), Vec::new());
        loop {
            self.array_space()?;
            if self.cursor.eat(b']') {
                break;
            }
            let (item, mark) = self.value(depth + 1)?;
            items.push(item);
            marks.push(mark);
            self.array_space()?;
            if self.cursor.eat(b']') {
                break;
            }
            if !self.cursor.eat(b',') {
                return Err(self.cursor.unexpected("`,` or `]`"));
            }
        }
        Ok((Value::Array(items), Mark { at, children: marks }))
    }

    /// Whitespace, newlines and comments between the elements of an array.
    fn array_space(&mut self) -> Scan<()> {
        loop {
            self.cursor.spaces();
            self.cursor.comment()?;
            if !self.cursor.newline()? {
                return Ok(());
            }
        }
    }

    /// `{ a = 1, b.c = 2 }`, on one line and without a trailing comma.
    fn inline_table(&mut self, depth: usize, at: Position) -> Scan<(Value, Mark)> {
        self.check_depth(depth)?;
        self.cursor.at += 1;
        let table = self.tree.open_inline(depth, at);
        self.cursor.spaces();
        if !self.cursor.eat(b'}') {
            loop {
                self.key_value(table)?;
                self.cursor.spaces();
                if self.cursor.eat(b'}') {
                    break;
                }
                if !self.cursor.eat(b',') {
                    return Err(self.cursor.unexpected("`,` or `}`"));
                }
                self.cursor.spaces();
                if self.cursor.peek() == Some(b'}') {
                    let message = "an inline table cannot end with a comma";
                    return Err(Fault::new(ErrorKind::UnexpectedCharacter, self.cursor.at, message));
                }
            }
        }
        Ok(self.tree.close_inline(table))
    }
}
