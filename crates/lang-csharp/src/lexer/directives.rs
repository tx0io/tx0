//! Which branches of `#if` groups the parser reads.
//!
//! The symbols a compiler would define come from the project, which the parser does not
//! know. It reads as much as it safely can: a symbol that the file defines with `#define`
//! is true and one it removes with `#undef` is false; others are unknown. A condition is
//! evaluated with `!`, `&&`, `||`, `==`, `!=`, parentheses, `true` and `false`, and an
//! unknown value counts as true. A few symbol names that are only ever used to switch code
//! off, such as `NEVER`, `UNUSED` and `DISABLED`, count as false. So the first branch whose condition is not known to be
//! false is read, and the branches after it are not; `#if false` hides its branch, and of
//! `#if NET ... #else ... #endif` the first branch is read. Every branch was written to be
//! compiled under some configuration, so the branch that is read is valid code.

/// What a directive line says, as far as conditional compilation is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    If,
    Elif,
    Else,
    Endif,
    Define,
    Undef,
    Other,
}

/// The name of a directive and the text after it, from the text after `#`.
pub(super) fn split(line: &[u8]) -> (Kind, &[u8]) {
    let line = trim_start(line);
    let name_len = line.iter().take_while(|b| b.is_ascii_alphabetic()).count();
    let (name, rest) = line.split_at(name_len);
    let kind = match name {
        b"if" => Kind::If,
        b"elif" => Kind::Elif,
        b"else" => Kind::Else,
        b"endif" => Kind::Endif,
        b"define" => Kind::Define,
        b"undef" => Kind::Undef,
        _ => Kind::Other,
    };
    (kind, rest)
}

fn trim_start(text: &[u8]) -> &[u8] {
    let blanks = text.iter().take_while(|&&b| b == b' ' || b == b'\t').count();
    &text[blanks..]
}

/// One `#if` group that is open.
#[derive(Clone, Copy, Debug)]
struct Group {
    /// Whether a branch of the group has been read, or none can be because the code around
    /// it is not read.
    taken: bool,
    /// Whether the current branch is read.
    active: bool,
}

/// The open groups and the symbols the file defines.
#[derive(Debug, Default)]
pub(super) struct Conditionals {
    groups: Vec<Group>,
    /// Symbols set by `#define` (true) or `#undef` (false), in the order they were set.
    symbols: Vec<(Vec<u8>, bool)>,
}

/// What went wrong with a directive.
pub(super) type Problem = Option<&'static str>;

impl Conditionals {
    /// Whether code at this point is read.
    pub(super) fn active(&self) -> bool {
        self.groups.last().is_none_or(|g| g.active)
    }

    /// Applies one directive.
    pub(super) fn apply(&mut self, kind: Kind, rest: &[u8]) -> Problem {
        match kind {
            Kind::If => {
                let outer = self.active();
                let value = outer && self.evaluate(rest) != Some(false);
                self.groups.push(Group { taken: value || !outer, active: value });
                None
            }
            Kind::Elif => {
                let Some(&group) = self.groups.last() else { return Some("`#elif` without `#if`") };
                let value = !group.taken && self.evaluate(rest) != Some(false);
                let last = self.groups.last_mut().expect("a group is open");
                last.active = value;
                last.taken |= value;
                None
            }
            Kind::Else => {
                let Some(last) = self.groups.last_mut() else { return Some("`#else` without `#if`") };
                last.active = !last.taken;
                last.taken = true;
                None
            }
            Kind::Endif => {
                if self.groups.pop().is_none() {
                    return Some("`#endif` without `#if`");
                }
                None
            }
            Kind::Define | Kind::Undef => {
                if self.active() {
                    let name = symbol(rest);
                    if !name.is_empty() {
                        self.symbols.push((name.to_vec(), kind == Kind::Define));
                    }
                }
                None
            }
            Kind::Other => None,
        }
    }

    /// Whether groups are still open at the end of the file.
    pub(super) fn unclosed(&self) -> bool {
        !self.groups.is_empty()
    }

    /// The value of a condition: `None` when it depends on symbols the file does not set.
    fn evaluate(&self, text: &[u8]) -> Option<bool> {
        let mut eval = Eval { text, pos: 0, conditionals: self, depth: 0 };
        let value = eval.or();
        eval.blanks();
        // Anything left over, other than a comment, makes the value unknown.
        if eval.pos < text.len() && !text[eval.pos..].starts_with(b"//") {
            return None;
        }
        value
    }

    fn lookup(&self, name: &[u8]) -> Option<bool> {
        match name {
            b"true" => Some(true),
            b"false" | b"FALSE" | b"NEVER" | b"UNUSED" | b"_UNUSED" | b"NOTUSED" | b"NOT_USED"
            | b"DISABLED" | b"DEAD_CODE" | b"DEADCODE" => Some(false),
            _ => self.symbols.iter().rev().find(|(n, _)| n == name).map(|&(_, v)| v),
        }
    }
}

/// The symbol at the start of a `#define` or `#undef`.
fn symbol(rest: &[u8]) -> &[u8] {
    let rest = trim_start(rest);
    let len = rest.iter().take_while(|&&b| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80).count();
    &rest[..len]
}

/// Values are three-valued: `None` is unknown.
struct Eval<'a> {
    text: &'a [u8],
    pos: usize,
    conditionals: &'a Conditionals,
    depth: u32,
}

impl Eval<'_> {
    fn blanks(&mut self) {
        while matches!(self.text.get(self.pos), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
    }

    fn eat(&mut self, op: &[u8]) -> bool {
        self.blanks();
        if self.text[self.pos..].starts_with(op) {
            self.pos += op.len();
            true
        } else {
            false
        }
    }

    fn or(&mut self) -> Option<bool> {
        let mut value = self.and();
        while self.eat(b"||") {
            let right = self.and();
            value = match (value, right) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(false), Some(false)) => Some(false),
                _ => None,
            };
        }
        value
    }

    fn and(&mut self) -> Option<bool> {
        let mut value = self.equality();
        while self.eat(b"&&") {
            let right = self.equality();
            value = match (value, right) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                _ => None,
            };
        }
        value
    }

    fn equality(&mut self) -> Option<bool> {
        let mut value = self.unary();
        loop {
            let negate = if self.eat(b"==") {
                false
            } else if self.eat(b"!=") {
                true
            } else {
                return value;
            };
            let right = self.unary();
            value = match (value, right) {
                (Some(a), Some(b)) => Some((a == b) != negate),
                _ => None,
            };
        }
    }

    fn unary(&mut self) -> Option<bool> {
        self.blanks();
        if self.depth > 64 {
            self.pos = self.text.len();
            return None;
        }
        self.depth += 1;
        let value = if self.text.get(self.pos) == Some(&b'!') && self.text.get(self.pos + 1) != Some(&b'=') {
            self.pos += 1;
            self.unary().map(|v| !v)
        } else if self.eat(b"(") {
            let value = self.or();
            if !self.eat(b")") {
                self.pos = self.text.len();
                return None;
            }
            value
        } else {
            let name = symbol(&self.text[self.pos..]);
            if name.is_empty() {
                self.pos = self.text.len();
                return None;
            }
            self.pos += name.len();
            self.conditionals.lookup(name)
        };
        self.depth -= 1;
        value
    }
}
