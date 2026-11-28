//! The functions that declarations say do not return, found in a stream of tokens.

/// Finds the functions that declarations among tokens say do not return: with
/// `_Noreturn`, `[[noreturn]]` or `__attribute__((noreturn))`. The name is the first
/// identifier at the top level of the declaration that a `(` follows, other than the
/// keywords of attributes. Tokens are given one at a time, so that the stream need not be
/// kept.
#[derive(Debug, Default)]
pub struct NoreturnScanner {
    found: Vec<Vec<u8>>,
    parens: u32,
    braces: u32,
    marked: bool,
    name: Option<Vec<u8>>,
    previous: Option<Vec<u8>>,
    /// Whether the tokens are not macro-expanded, so that a name such as
    /// `ABSL_ATTRIBUTE_NORETURN` marks a declaration as `noreturn` would.
    loose: bool,
}

const NOT_NAMES: &[&[u8]] = &[
    b"__attribute__",
    b"__attribute",
    b"__declspec",
    b"typeof",
    b"__typeof__",
    b"__typeof",
    b"asm",
    b"__asm__",
    b"__asm",
    b"sizeof",
    b"alignas",
    b"_Alignas",
    b"__alignof__",
    b"_Static_assert",
    b"static_assert",
];

impl NoreturnScanner {
    /// A scanner for tokens that macros have not replaced, which takes any identifier
    /// with `noreturn` in it, in any case, for the attribute.
    #[must_use]
    pub fn unexpanded() -> Self {
        Self { loose: true, ..Self::default() }
    }

    /// The names found since the last call.
    pub fn take(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.found)
    }

    fn finish(&mut self) {
        if self.marked
            && let Some(n) = self.name.take()
            && !self.found.contains(&n)
        {
            self.found.push(n);
        }
        self.marked = false;
        self.name = None;
    }

    /// Takes the next token.
    pub fn feed(&mut self, token: &[u8]) {
        match token {
            b"(" => {
                if self.parens == 0
                    && self.braces == 0
                    && self.name.is_none()
                    && let Some(p) = &self.previous
                    && p.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
                    && !NOT_NAMES.contains(&p.as_slice())
                {
                    self.name = Some(p.clone());
                }
                self.parens += 1;
            }
            b")" => self.parens = self.parens.saturating_sub(1),
            b"{" if self.parens == 0 => {
                if self.braces == 0 {
                    self.finish();
                }
                self.braces += 1;
            }
            b"}" if self.parens == 0 => {
                self.braces = self.braces.saturating_sub(1);
                if self.braces == 0 {
                    self.marked = false;
                    self.name = None;
                }
            }
            b";" if self.parens == 0 && self.braces == 0 => self.finish(),
            b"noreturn" | b"__noreturn__" | b"_Noreturn" | b"__noreturn" if self.braces == 0 => {
                self.marked = true;
            }
            _ if self.loose
                && self.braces == 0
                && token.len() >= 8
                && token.windows(8).any(|w| w.eq_ignore_ascii_case(b"noreturn")) =>
            {
                self.marked = true;
            }
            _ => {}
        }
        // Only identifiers can become names; others need not be copied.
        match &mut self.previous {
            Some(p) if token.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') => {
                p.clear();
                p.extend_from_slice(token);
            }
            _ if token.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') => {
                self.previous = Some(token.to_vec());
            }
            _ => self.previous = None,
        }
    }

    /// The names found so far, sorted.
    #[must_use]
    pub fn names(&self) -> Vec<Vec<u8>> {
        let mut out = self.found.clone();
        out.sort();
        out
    }
}

/// The functions that declarations among the tokens say do not return, sorted; see
/// [`NoreturnScanner`].
pub fn noreturn_names<'t>(tokens: impl Iterator<Item = &'t [u8]>) -> Vec<Vec<u8>> {
    let mut scanner = NoreturnScanner::default();
    for token in tokens {
        scanner.feed(token);
    }
    scanner.names()
}
