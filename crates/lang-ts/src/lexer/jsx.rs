//! JSX: tags, attributes and the text between tags.
//!
//! A tag is lexed with names that may contain dashes and strings without escapes. Its `>`
//! either opens the element's children, where text runs up to the next `<` or `{`, or, for
//! a closing or self-closing tag, ends the element. A closing tag ends the innermost open
//! element whatever its name, as in the TypeScript compiler; the parser reports a name that
//! does not match.

use tx0_syntax::{SyntaxKind, TriviaClass};

use super::chars::{decode, is_id_continue, is_id_start};
use super::{Context, JSX_START, Lexer, NEWLINE_BEFORE};
use crate::kind::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct Tag {
    closing: bool,
    self_closing: bool,
    state: TagState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TagState {
    /// Before or inside the tag name; `seen` once part of it has been lexed.
    Name {
        seen: bool,
    },
    /// Inside type arguments after the name, `<Select<Option>>`, at the given depth of
    /// angle brackets.
    TypeArgs(u32),
    Attributes,
}

impl Tag {
    pub(super) fn opening() -> Self {
        Self { closing: false, self_closing: false, state: TagState::Name { seen: false } }
    }

    fn closing() -> Self {
        Self { closing: true, ..Self::opening() }
    }
}

impl Lexer<'_> {
    /// Lexes what comes between tags: text, or the `<` or `{` after it. Returns false at the
    /// end of the text.
    pub(super) fn jsx_child(&mut self) -> bool {
        let start = self.pos;
        let Some(&byte) = self.text.get(start) else { return false };
        match byte {
            b'{' => {
                self.stack.push(Context::JsxBrace { open: self.next_index() });
                self.pos += 1;
                self.push(L_BRACE, start, 0);
                self.prediction.operand_ok = true;
            }
            b'<' => {
                self.pos += 1;
                let closing = self.peek(0) == b'/';
                let (tag, flags) = if closing { (Tag::closing(), 0) } else { (Tag::opening(), JSX_START) };
                self.stack.push(Context::JsxTag(tag));
                self.push(LT, start, flags);
            }
            _ => self.jsx_text(start),
        }
        true
    }

    /// Text between tags. Text that is only whitespace with a line break has no meaning in
    /// JSX, so it is trivia; any other text is a `JSX_TEXT` token.
    fn jsx_text(&mut self, start: usize) {
        let rest = &self.text[start..];
        let len = rest.iter().position(|&b| b == b'<' || b == b'{').unwrap_or(rest.len());
        self.pos = start + len;
        let text = &rest[..len];
        for (offset, &byte) in text.iter().enumerate() {
            let suggestion = match byte {
                b'>' => "unexpected token; did you mean `{'>'}` or `&gt;`?",
                b'}' => "unexpected token; did you mean `{'}'}` or `&rbrace;`?",
                _ => continue,
            };
            self.error(start + offset, start + offset + 1, suggestion);
        }
        let blank = text.iter().all(u8::is_ascii_whitespace);
        if blank && text.iter().any(|&b| b == b'\n' || b == b'\r') {
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
        } else {
            self.push(JSX_TEXT, start, 0);
        }
    }

    /// Lexes one token inside a tag.
    pub(super) fn jsx_tag_token(&mut self, flags: &mut u8) -> SyntaxKind {
        let start = self.pos;
        let byte = self.text[start];
        let Some(&Context::JsxTag(mut tag)) = self.stack.last() else { unreachable!("called inside a tag") };
        if let TagState::TypeArgs(depth) = tag.state {
            let kind = match byte {
                b'<' => {
                    self.pos += 1;
                    tag.state = TagState::TypeArgs(depth + 1);
                    LT
                }
                b'>' => {
                    self.pos += 1;
                    tag.state = if depth == 1 { TagState::Attributes } else { TagState::TypeArgs(depth - 1) };
                    GT
                }
                _ => {
                    let newline = *flags & NEWLINE_BEFORE != 0;
                    let kind = self.token(flags, newline);
                    self.after_token(kind, newline);
                    return kind;
                }
            };
            self.set_tag(tag);
            return kind;
        }
        let kind = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$' => self.jsx_name(start, &mut tag),
            0x80.. if decode(self.text, start).is_some_and(|(c, _)| is_id_start(c)) => {
                self.jsx_name(start, &mut tag)
            }
            b'"' | b'\'' => {
                self.jsx_string(start, byte);
                tag.state = TagState::Attributes;
                STRING
            }
            b'{' => {
                tag.state = TagState::Attributes;
                self.set_tag(tag);
                self.stack.push(Context::JsxBrace { open: self.next_index() });
                self.pos += 1;
                self.prediction.operand_ok = true;
                return L_BRACE;
            }
            b'<' if tag.state == (TagState::Name { seen: true }) => {
                self.pos += 1;
                tag.state = TagState::TypeArgs(1);
                LT
            }
            b'<' => {
                // An element as the value of an attribute.
                self.pos += 1;
                tag.state = TagState::Attributes;
                self.set_tag(tag);
                *flags |= JSX_START;
                self.stack.push(Context::JsxTag(Tag::opening()));
                return LT;
            }
            b'>' => {
                self.pos += 1;
                self.stack.pop();
                if tag.closing {
                    if let Some(Context::JsxChildren) = self.stack.last() {
                        self.stack.pop();
                    }
                    self.element_done();
                } else if tag.self_closing {
                    self.element_done();
                } else {
                    self.stack.push(Context::JsxChildren);
                }
                return GT;
            }
            b'/' => {
                self.pos += 1;
                if !tag.closing && self.peek(0) == b'>' {
                    tag.self_closing = true;
                }
                SLASH
            }
            b'.' | b':' => {
                self.pos += 1;
                if byte == b'.' { DOT } else { COLON }
            }
            b'=' => {
                self.pos += 1;
                tag.state = TagState::Attributes;
                EQ
            }
            _ => {
                let newline = *flags & NEWLINE_BEFORE != 0;
                return self.token(flags, newline);
            }
        };
        self.set_tag(tag);
        kind
    }

    fn set_tag(&mut self, tag: Tag) {
        if let Some(Context::JsxTag(top)) = self.stack.last_mut() {
            *top = tag;
        }
    }

    /// After the end of an element: back to the enclosing element, or, at the outermost one,
    /// to ordinary code, where the element was an operand.
    fn element_done(&mut self) {
        if !matches!(self.stack.last(), Some(Context::JsxChildren | Context::JsxTag(_))) {
            self.prediction.operand_ok = false;
        }
    }

    /// A name in a tag: an identifier that may contain dashes. Keywords are names here too.
    fn jsx_name(&mut self, start: usize, tag: &mut Tag) -> SyntaxKind {
        self.pos = start;
        while let Some(&byte) = self.text.get(self.pos) {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'-') {
                self.pos += 1;
            } else if byte >= 0x80
                && let Some((c, len)) = decode(self.text, self.pos)
                && is_id_continue(c)
            {
                self.pos += len;
            } else {
                break;
            }
        }
        tag.state = match tag.state {
            TagState::Name { seen: false } => TagState::Name { seen: true },
            TagState::Name { seen: true } if matches!(self.prev, DOT | COLON) => {
                TagState::Name { seen: true }
            }
            _ => TagState::Attributes,
        };
        IDENT
    }

    /// An attribute value in quotes. JSX strings have no escape sequences and may span lines.
    fn jsx_string(&mut self, start: usize, quote: u8) {
        if let Some(len) = self.text[start + 1..].iter().position(|&b| b == quote) {
            self.pos = start + 1 + len + 1;
        } else {
            self.pos = self.text.len();
            self.error(start, self.pos, "unterminated string literal");
        }
    }
}
