//! What the `#define`s of a file can name when they expand: the identifiers in their
//! bodies, and the names that token pasting builds, such as `test_read_##EXT`, which makes
//! `test_read_BMP` from `BMP`, or `E##isName2`, which makes `utf8_isName2` from `utf8_`.
//!
//! The rules about unused names and unread values ask here before they report a name that
//! only a macro the code uses mentions.

use tx0_c::kind::{DEFINE_DIRECTIVE, IDENT};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::directives::Define;

/// The words of the macro bodies of a file.
#[derive(Debug, Default)]
pub(crate) struct MacroWords<'a> {
    /// The identifiers of the bodies, sorted, each with the name of a macro whose body has
    /// it.
    words: Vec<(&'a [u8], &'a [u8])>,
    /// The identifiers right before a `##`: the start of a pasted name.
    prefixes: Vec<&'a [u8]>,
    /// The identifiers right after a `##`: the end of a pasted name.
    suffixes: Vec<&'a [u8]>,
}

impl<'a> MacroWords<'a> {
    /// The words of the `#define`s of the checked file. Pasted pieces that are parameters
    /// of their macro are left out, since the argument replaces them, and so are pieces of
    /// one character, which would match too much.
    pub(crate) fn of(cx: &Context<'a>) -> Self {
        let mut out = Self::default();
        if !cx.text_has("#") {
            return out;
        }
        for node in cx.nodes_of(DEFINE_DIRECTIVE) {
            let Some(define) = Define::of(node) else { continue };
            let params: Vec<&[u8]> = define.param_names().iter().map(|t| t.text()).collect();
            let tokens = define.body_tokens();
            for (i, token) in tokens.iter().enumerate() {
                if token.kind() == IDENT {
                    out.words.push((token.text(), define.name.text()));
                }
                if token.text() != b"##" {
                    continue;
                }
                let piece = |t: Option<&tx0_syntax::SyntaxToken<'a>>| {
                    t.map(|t| t.text()).filter(|w| {
                        w.len() > 1
                            && !params.contains(w)
                            && w.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    })
                };
                if let Some(before) = piece(i.checked_sub(1).and_then(|p| tokens.get(p))) {
                    out.prefixes.push(before);
                }
                if let Some(after) = piece(tokens.get(i + 1)) {
                    out.suffixes.push(after);
                }
            }
        }
        out.words.sort_unstable();
        out.words.dedup();
        out
    }

    /// Whether a macro that `node` uses may name `name` when it expands: the body of a macro
    /// whose name occurs in `node` mentions it, or a pasted name may be it.
    pub(crate) fn mention_in(&self, name: &[u8], node: SyntaxNode<'_>) -> bool {
        if self.pasted(name) {
            return true;
        }
        let start = self.words.partition_point(|(w, _)| *w < name);
        let macros: Vec<&[u8]> =
            self.words[start..].iter().take_while(|(w, _)| *w == name).map(|(_, m)| *m).collect();
        !macros.is_empty() && node.tokens().any(|t| t.kind() == IDENT && macros.contains(&t.text()))
    }

    /// Whether a pasted name may be `name`, which no body mentions as a whole.
    pub(crate) fn pasted(&self, name: &[u8]) -> bool {
        self.prefixes.iter().any(|p| name.len() > p.len() && name.starts_with(p))
            || self.suffixes.iter().any(|s| name.len() > s.len() && name.ends_with(s))
    }
}

/// Whether the checked file includes a C source file, as `xmltok.c` includes
/// `xmltok_ns.c`, whose code may use the file's static functions and variables.
pub(crate) fn includes_source(cx: &Context<'_>) -> bool {
    cx.text_has(".c\"")
        && cx.text().lines().any(|line| {
            let line = line.trim_start();
            line.starts_with('#')
                && line[1..].trim_start().starts_with("include")
                && (line.trim_end().ends_with(".c\"") || line.trim_end().ends_with(".c>"))
        })
}
