//! Which branches of conditional directives the parser reads.
//!
//! Without a configuration, the values of macros are unknown, so the parser cannot know
//! which branch of an `#if` a compiler would see. It reads as much as it safely can:
//!
//! 1. A condition is evaluated when it does not depend on unknown macros: `#if 0` and
//!    `#if 1`, and `!`, `&&`, `||` and parentheses over such values. Macros that a GNU C
//!    compiler does not define when it compiles C, `__cplusplus`, `__OBJC__`, `_MSC_VER`
//!    and `__ASSEMBLER__`, count as undefined, and so does `__ASSEMBLY__`, which by
//!    convention marks code for the assembler. So `#ifdef __cplusplus` is false. A branch
//!    whose condition is false, and every branch after one whose condition is true, is not
//!    read.
//! 2. Nor is a branch that cannot follow the token before the group at all, as a number
//!    cannot follow a number. That happens when a table has its rows for ASCII and for
//!    EBCDIC in two groups of their own.
//! 3. Of the other branches, all are read, one after the other, when the group stands
//!    where a declaration, statement or list element can start, after `;`, `{`, `}`, `,`
//!    or `:` or at the start of the file, and each branch is self-contained: its brackets
//!    balance without closing one opened before it, and it is empty or ends with `;`, `}`
//!    or `,`, with `,` if the group follows one. That holds for alternative declarations,
//!    statements, enumerators and initializers, which then all get parsed.
//! 4. Otherwise only the first of them is read. Branches that split a construct, such as
//!    alternative function headers before one body, or `if (a) {` and `if (b) {` before
//!    one block, would not parse when read one after the other.
//!
//! A group decided by rule 4 with a branch that opens or closes brackets of the code around
//! it makes an assumption when the branch it reads has a condition that is one macro, `X`,
//! `defined X` or `!X`, as in `#if X`, `#ifdef X` or `#ifndef X`: that the condition holds.
//! A later such group takes that assumption for the same macro, so that `#if !X` after
//! `#if X` reads the other side. That keeps constructs split over two groups whole, as a
//! `switch (op) {` in the `#else` of one group and its `}` in an `#if !X` of its own, which
//! reading the first branch of each would leave with one bracket too many. Other groups
//! neither make nor take assumptions.
//!
//! The text of a branch that is not read becomes one `INACTIVE` trivia piece, from the end
//! of the directive before it to the `#` of the directive after it; directives nested in
//! it are part of that text. Only significant tokens outside directives count for the
//! brackets and the last token of a branch; the decision for a nested group is made first,
//! and what it reads counts towards the branch around it and is what the next group
//! follows.

use tx0_syntax::SyntaxKind;

use crate::kind::*;

/// The conditional directives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Conditional {
    If,
    Ifdef,
    Ifndef,
    Elif,
    Elifdef,
    Elifndef,
    Else,
    Endif,
}

/// Macros that are not defined when C is compiled.
const UNDEFINED: [&[u8]; 5] = [b"__cplusplus", b"__OBJC__", b"_MSC_VER", b"__ASSEMBLER__", b"__ASSEMBLY__"];

/// What the tokens of a branch, as far as they are read, look like from the outside.
#[derive(Clone, Copy, Debug)]
struct Stats {
    /// Brackets opened minus brackets closed.
    delta: i64,
    /// The lowest value of `delta` at any point, zero or below.
    min: i64,
    first: SyntaxKind,
    last: SyntaxKind,
    empty: bool,
}

impl Stats {
    const EMPTY: Self = Self { delta: 0, min: 0, first: SyntaxKind::EOF, last: SyntaxKind::EOF, empty: true };

    fn token(&mut self, kind: SyntaxKind) {
        match kind {
            L_PAREN | L_BRACK | L_BRACE => self.delta += 1,
            R_PAREN | R_BRACK | R_BRACE => {
                self.delta -= 1;
                self.min = self.min.min(self.delta);
            }
            _ => {}
        }
        if self.empty {
            self.first = kind;
        }
        self.last = kind;
        self.empty = false;
    }

    /// These tokens followed by those of `next`.
    fn then(self, next: Self) -> Self {
        if next.empty {
            return Self { delta: self.delta + next.delta, min: self.min.min(self.delta + next.min), ..self };
        }
        Self {
            delta: self.delta + next.delta,
            min: self.min.min(self.delta + next.min),
            first: if self.empty { next.first } else { self.first },
            last: next.last,
            empty: self.empty && next.empty,
        }
    }

    /// Whether the tokens can follow `before` at all: a number followed by a number or a
    /// name never can.
    fn can_follow(self, before: SyntaxKind) -> bool {
        const NUMBERS: [SyntaxKind; 3] = [INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL];
        !(NUMBERS.contains(&before) && (NUMBERS.contains(&self.first) || self.first == IDENT))
    }

    /// Whether the tokens can stand alone after `before`.
    fn self_contained(self, before: SyntaxKind) -> bool {
        let end = if before == COMMA {
            self.last == COMMA
        } else {
            matches!(self.last, SEMICOLON | R_BRACE | COMMA)
        };
        self.delta == 0 && self.min >= 0 && (self.empty || end)
    }
}

#[derive(Debug)]
struct Branch {
    /// The value of the condition, if known. `#else` has none: it is read unless an
    /// earlier branch certainly is.
    condition: Option<bool>,
    /// The value of the condition by the assumptions made before (see the module), if it
    /// is one macro whose value was assumed.
    assumed: Option<bool>,
    /// The condition as one macro, if it is one (see [`atom`]).
    atom: Option<Atom>,
    /// The pieces of the branch, from the one after its directive to the `#` of the next
    /// directive of the group.
    start: u32,
    end: u32,
    stats: Stats,
}

#[derive(Debug)]
struct Group {
    /// The piece of the `#` of the opening directive, for errors.
    hash: u32,
    /// The last significant token before the group.
    before: SyntaxKind,
    branches: Vec<Branch>,
    has_else: bool,
}

/// Follows the conditional groups while the lexer goes through the text, and decides each
/// when it ends.
#[derive(Debug)]
pub(super) struct Tracker {
    groups: Vec<Group>,
    /// The last significant token outside directives.
    last: SyntaxKind,
    /// Ranges of pieces that are not read, in no particular order. Ranges nested in
    /// others may appear.
    pub(super) inactive: Vec<(u32, u32)>,
    /// Errors by the piece of the `#` of their directive.
    pub(super) errors: Vec<(u32, &'static str)>,
    /// The values assumed for macros by groups decided before (see the module): by the
    /// macro, as an [`Atom`]'s key, whether its atom is true.
    assumed: std::collections::HashMap<Key, bool>,
}

impl Default for Tracker {
    fn default() -> Self {
        Self {
            groups: Vec::new(),
            last: SyntaxKind::EOF,
            inactive: Vec::new(),
            errors: Vec::new(),
            assumed: std::collections::HashMap::new(),
        }
    }
}

/// A condition that is one macro: `X` or `defined X`, as the key `X` or `defined X`, and
/// whether the condition is that (`true`) or its negation (`false`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Atom {
    key: Key,
    holds: bool,
}

/// A macro as an [`Atom`] names it, with `defined` or without. Most macro names are short
/// and kept in place: an atom is made for every conditional directive, and a kernel tree
/// has millions of them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Key {
    Short { defined: bool, len: u8, name: [u8; SHORT_KEY] },
    Long { defined: bool, name: Vec<u8> },
}

/// The longest name a [`Key`] keeps in place.
const SHORT_KEY: usize = 30;

impl Key {
    fn new(defined: bool, name: &[u8]) -> Self {
        match u8::try_from(name.len()) {
            Ok(len) if name.len() <= SHORT_KEY => {
                let mut bytes = [0; SHORT_KEY];
                bytes[..name.len()].copy_from_slice(name);
                Self::Short { defined, len, name: bytes }
            }
            _ => Self::Long { defined, name: name.to_vec() },
        }
    }
}

/// The condition of a directive as one macro, if it is one: `#ifdef X`, `#ifndef X`, and
/// `#if` or `#elif` with `X`, `defined X` or `defined(X)`, in parentheses or after `!`.
pub(super) fn atom(which: Conditional, tokens: &[(SyntaxKind, &[u8])]) -> Option<Atom> {
    let defined = |name: &[u8]| Key::new(true, name);
    match (which, tokens) {
        (Conditional::Ifdef | Conditional::Elifdef, [(IDENT, name)]) => {
            Some(Atom { key: defined(name), holds: true })
        }
        (Conditional::Ifndef | Conditional::Elifndef, [(IDENT, name)]) => {
            Some(Atom { key: defined(name), holds: false })
        }
        (Conditional::If | Conditional::Elif, _) => {
            let mut tokens = tokens;
            let mut holds = true;
            loop {
                match tokens {
                    [(BANG, _), rest @ ..] => {
                        holds = !holds;
                        tokens = rest;
                    }
                    [(L_PAREN, _), rest @ .., (R_PAREN, _)] => tokens = rest,
                    [(IDENT, b"defined"), (IDENT, name)]
                    | [(IDENT, b"defined"), (L_PAREN, _), (IDENT, name), (R_PAREN, _)] => {
                        return Some(Atom { key: defined(name), holds });
                    }
                    [(IDENT, name)] => return Some(Atom { key: Key::new(false, name), holds }),
                    _ => return None,
                }
            }
        }
        _ => None,
    }
}

impl Tracker {
    /// A significant token outside directives.
    pub(super) fn token(&mut self, kind: SyntaxKind) {
        self.last = kind;
        if let Some(group) = self.groups.last_mut() {
            group.branches.last_mut().expect("a group has a branch").stats.token(kind);
        }
    }

    /// A conditional directive whose `#` is piece `hash` and whose line ends before piece
    /// `after`.
    pub(super) fn directive(
        &mut self,
        which: Conditional,
        condition: Option<bool>,
        atom: Option<Atom>,
        hash: u32,
        after: u32,
    ) {
        let assumed = atom
            .as_ref()
            .filter(|_| !self.assumed.is_empty())
            .and_then(|atom| self.assumed.get(&atom.key).map(|&value| value == atom.holds));
        let branch = Branch { condition, assumed, atom, start: after, end: after, stats: Stats::EMPTY };
        match which {
            Conditional::If | Conditional::Ifdef | Conditional::Ifndef => {
                self.groups.push(Group { hash, before: self.last, branches: vec![branch], has_else: false });
            }
            Conditional::Elif | Conditional::Elifdef | Conditional::Elifndef | Conditional::Else => {
                let Some(group) = self.groups.last_mut() else {
                    self.errors.push((hash, "conditional directive without `#if`"));
                    return;
                };
                if group.has_else {
                    self.errors.push((hash, "conditional directive after `#else`"));
                }
                group.branches.last_mut().expect("a group has a branch").end = hash;
                group.branches.push(branch);
                group.has_else |= which == Conditional::Else;
            }
            Conditional::Endif => {
                let Some(mut group) = self.groups.pop() else {
                    self.errors.push((hash, "`#endif` without `#if`"));
                    return;
                };
                group.branches.last_mut().expect("a group has a branch").end = hash;
                self.close(&group);
            }
        }
    }

    /// Closes the groups left open at the end of the text, which ends before piece `end`.
    pub(super) fn finish(&mut self, end: u32) {
        while let Some(mut group) = self.groups.pop() {
            self.errors.push((group.hash, "unterminated conditional directive"));
            group.branches.last_mut().expect("a group has a branch").end = end;
            self.close(&group);
        }
    }

    fn close(&mut self, group: &Group) {
        let candidates_by = |assuming: bool| {
            let mut candidates = Vec::new();
            let mut taken = false;
            for (index, branch) in group.branches.iter().enumerate() {
                let condition = if assuming { branch.condition.or(branch.assumed) } else { branch.condition };
                if taken || condition == Some(false) || !branch.stats.can_follow(group.before) {
                    continue;
                }
                candidates.push(index);
                taken = condition == Some(true);
            }
            candidates
        };
        let mut candidates = candidates_by(false);
        let boundary = matches!(group.before, SEMICOLON | L_BRACE | R_BRACE | COMMA | COLON)
            || group.before == SyntaxKind::EOF;
        let all = boundary
            && candidates.iter().all(|&index| group.branches[index].stats.self_contained(group.before));
        // Only a group whose branches open or close brackets of the code around them splits
        // a construct; assumptions are made and taken for those alone.
        let splits = candidates.iter().any(|&index| {
            let stats = group.branches[index].stats;
            stats.delta != 0 || stats.min < 0
        });
        if !all && splits {
            candidates = candidates_by(true);
            if let Some(&first) = candidates.first() {
                let branch = &group.branches[first];
                if let (None, None, Some(atom)) = (branch.condition, branch.assumed, &branch.atom) {
                    self.assumed.insert(atom.key.clone(), atom.holds);
                }
            }
        }
        let mut read = Stats::EMPTY;
        for (index, branch) in group.branches.iter().enumerate() {
            // `candidates` is sorted, so a binary search keeps a group of many branches linear
            // enough.
            let active =
                candidates.first() == Some(&index) || all && candidates.binary_search(&index).is_ok();
            if active {
                read = read.then(branch.stats);
            } else if branch.start < branch.end {
                self.inactive.push((branch.start, branch.end));
            }
        }
        // What follows the group follows what of it was read.
        self.last = if read.empty { group.before } else { read.last };
        if let Some(parent) = self.groups.last_mut() {
            let stats = &mut parent.branches.last_mut().expect("a group has a branch").stats;
            *stats = stats.then(read);
        }
    }
}

/// The value of a condition, if it does not depend on unknown macros. `tokens` are the
/// significant tokens after the directive's name.
pub(super) fn evaluate(which: Conditional, tokens: &[(SyntaxKind, &[u8])]) -> Option<bool> {
    let name = || match tokens {
        [(IDENT, name), ..] => UNDEFINED.contains(name).then_some(false),
        _ => None,
    };
    match which {
        Conditional::Ifdef | Conditional::Elifdef => name(),
        Conditional::Ifndef | Conditional::Elifndef => name().map(|defined| !defined),
        Conditional::If | Conditional::Elif => {
            let mut eval = Eval { tokens, at: 0, depth: 0, failed: false };
            let value = eval.or();
            (!eval.failed && eval.at == tokens.len()).then_some(value).flatten()
        }
        Conditional::Else | Conditional::Endif => None,
    }
}

/// A small evaluator of conditions over known values, with unknown ones as `None`.
struct Eval<'a> {
    tokens: &'a [(SyntaxKind, &'a [u8])],
    at: usize,
    depth: u32,
    failed: bool,
}

impl Eval<'_> {
    fn peek(&self) -> SyntaxKind {
        self.tokens.get(self.at).map_or(SyntaxKind::EOF, |token| token.0)
    }

    fn or(&mut self) -> Option<bool> {
        let mut value = self.and();
        while self.peek() == PIPE2 && !self.failed {
            self.at += 1;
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
        let mut value = self.compare();
        while self.peek() == AMP2 && !self.failed {
            self.at += 1;
            let right = self.compare();
            value = match (value, right) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                _ => None,
            };
        }
        value
    }

    /// Comparisons and arithmetic, whose value is not known.
    fn compare(&mut self) -> Option<bool> {
        const OPERATORS: tx0_syntax::TokenSet = tx0_syntax::TokenSet::new(&[
            EQ2, NEQ, LT, GT, LT_EQ, GT_EQ, PLUS, MINUS, STAR, SLASH, PERCENT, LT2, GT2, AMP, PIPE, CARET,
        ]);
        let mut value = self.unary();
        while OPERATORS.contains(self.peek()) && !self.failed {
            self.at += 1;
            self.unary();
            value = None;
        }
        value
    }

    fn unary(&mut self) -> Option<bool> {
        if self.depth >= 64 {
            self.failed = true;
            return None;
        }
        self.depth += 1;
        let value = self.unary_inner();
        self.depth -= 1;
        value
    }

    fn unary_inner(&mut self) -> Option<bool> {
        let Some(&(kind, text)) = self.tokens.get(self.at) else {
            self.failed = true;
            return None;
        };
        self.at += 1;
        match kind {
            BANG => self.unary().map(|value| !value),
            L_PAREN => {
                let value = self.or();
                if self.peek() == R_PAREN {
                    self.at += 1;
                } else {
                    self.failed = true;
                }
                value
            }
            INT_LITERAL => Some(!is_zero(text)),
            IDENT if text == b"defined" => {
                let paren = self.peek() == L_PAREN;
                self.at += usize::from(paren);
                let value = if let Some(&(IDENT, name)) = self.tokens.get(self.at) {
                    UNDEFINED.contains(&name).then_some(false)
                } else {
                    self.failed = true;
                    None
                };
                self.at += 1;
                if paren {
                    if self.peek() == R_PAREN {
                        self.at += 1;
                    } else {
                        self.failed = true;
                    }
                }
                value
            }
            IDENT if UNDEFINED.contains(&text) => Some(false),
            IDENT => None,
            _ => {
                self.failed = true;
                None
            }
        }
    }
}

/// Whether an integer literal is zero, whatever its base and suffix.
fn is_zero(text: &[u8]) -> bool {
    let digits = match text {
        [b'0', b'x' | b'X' | b'b' | b'B', rest @ ..] => rest,
        _ => text,
    };
    digits
        .iter()
        .take_while(|byte| byte.is_ascii_hexdigit() || **byte == b'\'')
        .all(|&byte| byte == b'0' || byte == b'\'')
}
