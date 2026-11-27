//! Unicode escapes, which Java translates before it splits the text into tokens.
//!
//! A backslash followed by one or more `u` and four hexadecimal digits stands for the UTF-16
//! code unit with that value, anywhere in a file: `A` is `A`, also in a keyword, and
//! `\u000a` ends a line comment. A backslash starts an escape only if an even number of
//! backslashes comes right before it, so that `\\u0041` in a string stays six characters,
//! and a backslash that an escape produced never starts another escape. Where escapes
//! produce backslashes next to written ones, the backslashes pair up as in the compiler.
//!
//! The lexer reads the translated text and reports offsets in it; [`Source::written`] maps
//! them back to the text as written. Files without escapes, nearly all of them, are read as
//! they are.

use std::borrow::Cow;

use super::chars::memchr;

/// The text as the lexer reads it, with every escape replaced by the character it stands
/// for in UTF-8.
pub(super) struct Source<'a> {
    pub(super) text: Cow<'a, [u8]>,
    /// For each escape, the offsets where it starts and where it ends, as pairs of an
    /// offset in the translated text and the offset in the written text. Between escapes,
    /// both texts are the same.
    points: Vec<(u32, u32)>,
    /// Malformed escapes, as ranges of the written text.
    pub(super) errors: Vec<(usize, usize)>,
}

impl<'a> Source<'a> {
    pub(super) fn new(written: &'a [u8]) -> Self {
        let mut source = Self { text: Cow::Borrowed(written), points: Vec::new(), errors: Vec::new() };
        let mut out = Vec::new();
        let mut copied = 0;
        let mut from = 0;
        // As in the compiler, backslashes pair up: one that follows an unpaired backslash
        // is the second of a pair and starts nothing. A backslash produced by an escape
        // counts for the pairing of the backslashes after it, but an escape may follow it
        // all the same. Any other character ends the pairing.
        let mut pending_end = usize::MAX;
        let (mut unpaired, mut after_escape) = (false, false);
        while let Some(start) = memchr(b'\\', written, from) {
            if start != pending_end {
                (unpaired, after_escape) = (false, false);
            }
            from = start + 1;
            pending_end = from;
            if unpaired && !after_escape {
                (unpaired, after_escape) = (false, false);
                continue;
            }
            if written.get(start + 1) != Some(&b'u') {
                (unpaired, after_escape) = (!unpaired, false);
                continue;
            }
            let Some((unit, mut end)) = code_unit(written, start) else {
                let digits = start + 1 + written[start + 1..].iter().take_while(|&&b| b == b'u').count();
                let bad_end =
                    digits + written[digits..].iter().take(4).take_while(|b| b.is_ascii_hexdigit()).count();
                source.errors.push((start, bad_end));
                (unpaired, after_escape) = (false, false);
                continue;
            };
            unpaired = unit == u16::from(b'\\') && !unpaired;
            after_escape = true;
            let mut encoded = [0u8; 4];
            let bytes: &[u8] = if (0xd800..0xdc00).contains(&unit)
                && let Some((low, low_end)) =
                    code_unit(written, end).filter(|&(low, _)| (0xdc00..0xe000).contains(&low))
            {
                end = low_end;
                let c =
                    char::from_u32(0x10000 + ((u32::from(unit) - 0xd800) << 10) + (u32::from(low) - 0xdc00))
                        .expect("a surrogate pair is a character");
                c.encode_utf8(&mut encoded).as_bytes()
            } else if let Some(c) = char::from_u32(u32::from(unit)) {
                c.encode_utf8(&mut encoded).as_bytes()
            } else {
                // A lone surrogate is not a character. It is encoded as UTF-8 would encode
                // it, which is not valid UTF-8, so that it only fits into literals and
                // comments, where the language allows it.
                encoded[0] = 0xed;
                encoded[1] = 0x80 | ((unit >> 6) & 0x3f) as u8;
                encoded[2] = 0x80 | (unit & 0x3f) as u8;
                &encoded[..3]
            };
            out.extend_from_slice(&written[copied..start]);
            source.points.push((offset(out.len()), offset(start)));
            out.extend_from_slice(bytes);
            source.points.push((offset(out.len()), offset(end)));
            copied = end;
            from = end;
            pending_end = end;
        }
        if !source.points.is_empty() {
            out.extend_from_slice(&written[copied..]);
            source.text = Cow::Owned(out);
        }
        source
    }

    /// The offset in the written text of `offset` in the translated text. Offsets inside the
    /// character of an escape map to offsets inside the escape.
    #[inline]
    pub(super) fn written(&self, offset: usize) -> usize {
        if self.points.is_empty() {
            return offset;
        }
        let index = self.points.partition_point(|&(translated, _)| translated as usize <= offset);
        match index.checked_sub(1) {
            Some(index) => {
                let (translated, written) = self.points[index];
                written as usize + (offset - translated as usize)
            }
            None => offset,
        }
    }
}

/// The code unit of the escape whose backslash is at `at`, and the offset after it.
fn code_unit(text: &[u8], at: usize) -> Option<(u16, usize)> {
    if text.get(at) != Some(&b'\\') || text.get(at + 1) != Some(&b'u') {
        return None;
    }
    let digits = at + 1 + text[at + 1..].iter().take_while(|&&b| b == b'u').count();
    let hex = text.get(digits..digits + 4)?;
    let mut unit = 0u16;
    for &byte in hex {
        let digit = char::from(byte).to_digit(16)?;
        unit = unit << 4 | u16::try_from(digit).expect("a hexadecimal digit fits");
    }
    Some((unit, digits + 4))
}

/// An offset in a text that [`tx0_syntax::Lexed::new`] accepted, so that it fits in 32 bits.
#[allow(clippy::cast_possible_truncation)]
fn offset(value: usize) -> u32 {
    value as u32
}
