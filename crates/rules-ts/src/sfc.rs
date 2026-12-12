//! Vue single-file components: the code of their `<script>` and `<script setup>` blocks.
//!
//! A `.vue` file is read as JavaScript or TypeScript in which everything outside its script
//! blocks is blanked out: each byte becomes a space, line breaks stay. Positions in the
//! tree are then positions in the file, so findings, suppression comments and fixes land
//! where they belong. The blocks of a component share one module, as Vue compiles them.
//!
//! A block is a `<script` tag at the start of a line, as Vue's own tools write the blocks
//! of a component, up to its `</script>`. A block with `src` holds no code.

use tx0_ts::Dialect;

/// A script block: where its code starts and ends, and whether it is `<script setup>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Block {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) setup: bool,
}

/// What the script blocks of a component are written in, and the blocks.
#[derive(Debug)]
pub(crate) struct Scripts {
    pub(crate) dialect: Dialect,
    pub(crate) blocks: Vec<Block>,
}

/// The script blocks of a component.
pub(crate) fn scripts(text: &[u8]) -> Scripts {
    let mut blocks = Vec::new();
    let mut typescript = false;
    let mut jsx = false;
    let mut at = 0;
    while at < text.len() {
        let line_start = at == 0 || text[at - 1] == b'\n';
        if line_start
            && text[at..].starts_with(b"<script")
            && text.get(at + 7).is_some_and(|b| b.is_ascii_whitespace() || *b == b'>')
            && let Some(open_end) = tag_end(text, at + 7)
        {
            let tag = &text[at + 7..open_end];
            let start = open_end + 1;
            let end = find(text, start, b"</script").unwrap_or(text.len());
            match attribute(tag, b"lang") {
                Some(b"ts") => typescript = true,
                Some(b"tsx") => {
                    typescript = true;
                    jsx = true;
                }
                _ => {}
            }
            if attribute(tag, b"src").is_none() {
                blocks.push(Block { start, end, setup: word(tag, b"setup") });
            }
            at = end;
            continue;
        }
        at += 1;
    }
    let dialect = match (typescript, jsx) {
        (false, _) => Dialect::JAVASCRIPT,
        (true, false) => Dialect::TYPESCRIPT,
        (true, true) => Dialect::TSX,
    };
    Scripts { dialect, blocks }
}

/// The text of a component with everything but the code of its script blocks blanked out.
pub(crate) fn masked(text: &[u8], blocks: &[Block]) -> Vec<u8> {
    let mut out: Vec<u8> = text.iter().map(|&b| if b == b'\n' || b == b'\r' { b } else { b' ' }).collect();
    for block in blocks {
        out[block.start..block.end].copy_from_slice(&text[block.start..block.end]);
    }
    out
}

/// The values of an attribute in the template of a component, outside its script blocks:
/// where each value starts in the text, and the value without its quotes.
pub(crate) fn template_attributes<'t>(
    text: &'t [u8],
    blocks: &[Block],
    name: &[u8],
) -> Vec<(usize, &'t [u8])> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = find(text, from, name) {
        from = at + name.len();
        if blocks.iter().any(|b| (b.start..b.end).contains(&at))
            || at == 0
            || !text[at - 1].is_ascii_whitespace()
        {
            continue;
        }
        let mut i = from;
        while text.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        if text.get(i) != Some(&b'=') {
            continue;
        }
        i += 1;
        while text.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        let Some(&quote) = text.get(i).filter(|q| **q == b'"' || **q == b'\'') else { continue };
        let start = i + 1;
        let Some(len) = text[start..].iter().position(|&b| b == quote) else { break };
        out.push((start, &text[start..start + len]));
        from = start + len;
    }
    out
}

/// Whether a path is a single-file component.
pub(crate) fn is_component(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, extension)| extension == "vue")
}

/// The position of the `>` that ends a start tag, outside quoted attribute values.
fn tag_end(text: &[u8], from: usize) -> Option<usize> {
    let mut quote = None;
    for (i, &b) in text.iter().enumerate().skip(from) {
        match quote {
            Some(q) if b == q => quote = None,
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i),
            _ => {}
        }
    }
    None
}

fn find(text: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    text.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|i| from + i)
}

/// The value of an attribute of a start tag, without its quotes.
fn attribute<'t>(tag: &'t [u8], name: &[u8]) -> Option<&'t [u8]> {
    let mut at = 0;
    while let Some(i) = find(tag, at, name) {
        at = i + name.len();
        let before = i == 0 || tag[i - 1].is_ascii_whitespace();
        let rest = &tag[at..];
        let trimmed = rest.trim_ascii_start();
        if !before {
            continue;
        }
        let Some(value) = trimmed.strip_prefix(b"=") else {
            if rest.first().is_none_or(|b| b.is_ascii_whitespace() || *b == b'/') {
                return Some(b"");
            }
            continue;
        };
        let value = value.trim_ascii_start();
        return Some(match value.first() {
            Some(&q @ (b'"' | b'\'')) => {
                let inner = &value[1..];
                &inner[..inner.iter().position(|&b| b == q).unwrap_or(inner.len())]
            }
            _ => &value[..value.iter().position(u8::is_ascii_whitespace).unwrap_or(value.len())],
        });
    }
    None
}

/// Whether a start tag has an attribute without a value, as `setup`.
fn word(tag: &[u8], name: &[u8]) -> bool {
    attribute(tag, name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_keep_their_positions() {
        let text = b"<template>\n  <p>{{ a }}</p>\n</template>\n\n<script setup lang=\"ts\">\nconst a = 1\n</script>\n<style>p { color: red }</style>\n";
        let scripts = scripts(text);
        assert_eq!(scripts.dialect, Dialect::TYPESCRIPT);
        assert_eq!(scripts.blocks.len(), 1);
        assert!(scripts.blocks[0].setup);
        let out = masked(text, &scripts.blocks);
        assert_eq!(out.len(), text.len());
        let s = String::from_utf8(out).unwrap();
        assert_eq!(s.lines().count(), String::from_utf8_lossy(text).lines().count());
        assert!(s.contains("\nconst a = 1\n"));
        assert!(!s.contains("template") && !s.contains("color"));
    }

    #[test]
    fn two_blocks_src_and_attributes() {
        let text = b"<script lang='ts'>\nexport default {}\n</script>\n<script setup>\nlet b\n</script>\n<script src=\"./x.js\"></script>\n";
        let scripts = scripts(text);
        assert_eq!(scripts.dialect, Dialect::TYPESCRIPT);
        assert_eq!(scripts.blocks.iter().map(|b| b.setup).collect::<Vec<_>>(), [false, true]);
        let js = super::scripts(b"<script>\nlet a = '<script>'\n</script>\n");
        assert_eq!(js.dialect, Dialect::JAVASCRIPT);
        assert_eq!(js.blocks.len(), 1);
        assert!(!super::scripts(b"<script setupx>\n</script>").blocks[0].setup);
    }
}
