//! A backtracking matcher that counts its steps.
//!
//! It matches the way the engines of Java, JavaScript, Python, .NET and PCRE do: alternatives
//! and repetitions are tried in order of preference, and on failure the matcher returns to
//! the latest choice and tries the next one. It has none of their shortcuts, so the steps it
//! counts are the work a plain backtracking engine does; [`crate::redos`] uses them to
//! confirm that an input takes super-linear time. Atomic groups, possessive quantifiers and
//! lookarounds cut the choices made inside them, as in the engines.
//!
//! One shortcut is modelled because it changes the growth: since version 9, `java.util.regex`
//! remembers, for a greedy unbounded repetition of a group that is not itself inside a
//! repeated group or a lookbehind, the positions where a further iteration failed, and does
//! not try them again when the pattern has no back references. That makes `(a|a)*b` and
//! `(\w+\s?)*$` linear in Java, though not in the other engines.

use crate::Dialect;
use crate::set::{self, Set};
use crate::tree::{Group, Mode, Node};

/// The longest program compiled; counted repetitions are written out, so a pattern such as
/// `(a{1,100}){1,100}` is not.
const MAX_PROGRAM: usize = 20_000;

/// The flags in force while a part of a pattern is compiled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flags {
    pub(crate) ignore_case: bool,
    pub(crate) dot_all: bool,
    pub(crate) multiline: bool,
}

impl Flags {
    /// The flags after inline flags such as `i-s`, or `None` for flags that change what
    /// the pattern means in a way this crate does not follow (`x`).
    pub(crate) fn with(mut self, letters: &str) -> Option<Self> {
        let mut on = true;
        for c in letters.chars() {
            match c {
                '-' => on = false,
                'i' => self.ignore_case = on,
                's' => self.dot_all = on,
                'm' => self.multiline = on,
                'x' => return None,
                _ => {}
            }
        }
        Some(self)
    }
}

/// How a match has to cover the input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Semantics {
    /// The whole input, as `String.matches` or `re.fullmatch`.
    Full,
    /// A prefix of the input, as `re.match` or `Matcher.lookingAt`.
    Prefix,
    /// Any part of it, tried from each position in turn, as `Matcher.find` or `RegExp.test`.
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Assert {
    LineStart,
    LineEnd,
    Start,
    /// The end, or before a final line terminator.
    EndOrNewline,
    End,
    Word,
    NotWord,
}

#[derive(Clone, Copy, Debug)]
enum Inst {
    Char(Set),
    /// Try the first target, then the second.
    Split(u32, u32),
    Jmp(u32),
    Assert(Assert),
    /// Remember where an iteration of a loop that can match nothing starts.
    Mark(u32),
    /// Fail an iteration that matched nothing.
    Progress(u32),
    /// The head of a remembering loop (Java): go to `exit` at once from a position where a
    /// further iteration failed before; else try the next instruction, remembering the
    /// position if that fails.
    MemoSplit {
        exit: u32,
        slot: u32,
    },
    /// Start an atomic part: choices made inside are dropped at its end.
    AtomicStart,
    AtomicEnd,
    /// Start a lookaround: whether it is negative, how many characters it looks back, and
    /// where to go when a negative one does not match.
    LookStart {
        negative: bool,
        behind: u32,
        next: u32,
    },
    LookEnd,
    Match,
}

/// A compiled pattern.
#[derive(Debug)]
pub(crate) struct Program {
    insts: Vec<Inst>,
    marks: u32,
    memos: u32,
}

/// An entry of the backtracking stack.
#[derive(Clone, Copy, Debug)]
enum Entry {
    /// A choice not taken yet.
    Alt { pc: u32, pos: u32 },
    /// The start of an atomic part.
    Atomic,
    /// The start of a lookaround.
    Look { negative: bool, pos: u32, next: u32 },
    /// The value a mark had before it was set.
    Mark { mark: u32, old: u32 },
    /// The exit of a remembering loop, taken after an iteration from `pos` failed.
    Memo { pc: u32, pos: u32, slot: u32 },
}

/// The result of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) matched: bool,
    pub(crate) steps: u64,
    /// Whether the run stopped at its budget.
    pub(crate) exhausted: bool,
}

struct Compiler {
    insts: Vec<Inst>,
    marks: u32,
    memos: u32,
    dialect: Dialect,
    /// Inside a repeated group or a lookbehind, where Java does not remember positions.
    nested: bool,
    /// Nodes compiled so far, against [`MAX_COMPILE_WORK`]: a repetition of a body that
    /// emits nothing, as `(?:){4294967295}`, would otherwise loop without filling the
    /// program.
    work: usize,
}

/// The most nodes compiled for one pattern, copies of repeated bodies counted.
const MAX_COMPILE_WORK: usize = 100_000;

impl Program {
    /// Compiles a pattern, or `None` when it uses what the matcher does not model: back
    /// references, classes it cannot describe, lookbehinds of varying length, or a program
    /// that would be too long.
    pub(crate) fn new(node: &Node, dialect: Dialect, flags: Flags) -> Option<Self> {
        let mut c = Compiler { insts: Vec::new(), marks: 0, memos: 0, dialect, nested: false, work: 0 };
        let mut flags = flags;
        c.node(node, &mut flags)?;
        c.insts.push(Inst::Match);
        Some(Self { insts: c.insts, marks: c.marks, memos: c.memos })
    }

    /// Matches `input` from `start`, at most `budget` steps.
    #[allow(clippy::too_many_lines)] // One arm per instruction.
    fn run_at(
        &self,
        input: &[u8],
        start: u32,
        semantics: Semantics,
        budget: u64,
        steps: &mut u64,
        memo: &mut [Vec<bool>],
    ) -> Option<bool> {
        let mut stack: Vec<Entry> = Vec::new();
        let mut marks = vec![u32::MAX; self.marks as usize];
        let mut pc = 0u32;
        let mut pos = start;
        let len = u32::try_from(input.len()).unwrap_or(u32::MAX);
        loop {
            *steps += 1;
            if *steps > budget {
                return None;
            }
            let ok = match self.insts[pc as usize] {
                Inst::Char(s) => {
                    if pos < len && s & (1u128 << (input[pos as usize] & 0x7f)) != 0 {
                        pos += 1;
                        pc += 1;
                        true
                    } else {
                        false
                    }
                }
                Inst::Split(a, b) => {
                    stack.push(Entry::Alt { pc: b, pos });
                    pc = a;
                    true
                }
                Inst::Jmp(a) => {
                    pc = a;
                    true
                }
                Inst::Assert(a) => {
                    pc += 1;
                    assert_holds(a, input, pos)
                }
                Inst::Mark(m) => {
                    stack.push(Entry::Mark { mark: m, old: marks[m as usize] });
                    marks[m as usize] = pos;
                    pc += 1;
                    true
                }
                Inst::Progress(m) => {
                    pc += 1;
                    marks[m as usize] != pos
                }
                Inst::MemoSplit { exit, slot } => {
                    if memo[slot as usize][pos as usize] {
                        pc = exit;
                    } else {
                        stack.push(Entry::Memo { pc: exit, pos, slot });
                        pc += 1;
                    }
                    true
                }
                Inst::AtomicStart => {
                    stack.push(Entry::Atomic);
                    pc += 1;
                    true
                }
                Inst::AtomicEnd => {
                    cut(&mut stack, |e| matches!(e, Entry::Atomic));
                    pc += 1;
                    true
                }
                Inst::LookStart { negative, behind, next } => {
                    if pos < behind {
                        if negative {
                            pc = next;
                            true
                        } else {
                            false
                        }
                    } else {
                        stack.push(Entry::Look { negative, pos, next });
                        pos -= behind;
                        pc += 1;
                        true
                    }
                }
                Inst::LookEnd => match cut(&mut stack, |e| matches!(e, Entry::Look { .. })) {
                    // A lookbehind has a fixed length, so its body ends where it started.
                    Some(Entry::Look { negative: false, pos: at, .. }) => {
                        pos = at;
                        pc += 1;
                        true
                    }
                    _ => false,
                },
                Inst::Match => {
                    if semantics == Semantics::Full && pos != len {
                        false
                    } else {
                        return Some(true);
                    }
                }
            };
            if ok {
                continue;
            }
            // Backtrack.
            loop {
                *steps += 1;
                match stack.pop() {
                    None => return Some(false),
                    Some(Entry::Alt { pc: p, pos: q }) => {
                        pc = p;
                        pos = q;
                        break;
                    }
                    Some(Entry::Atomic) => {}
                    Some(Entry::Mark { mark, old }) => marks[mark as usize] = old,
                    Some(Entry::Memo { pc: p, pos: q, slot }) => {
                        memo[slot as usize][q as usize] = true;
                        pc = p;
                        pos = q;
                        break;
                    }
                    Some(Entry::Look { negative, pos: at, next }) => {
                        if negative {
                            // The body failed, so the negative lookaround holds.
                            pc = next;
                            pos = at;
                            break;
                        }
                    }
                }
            }
        }
    }

    /// Matches `input`, at most `budget` steps in all.
    pub(crate) fn run(&self, input: &[u8], semantics: Semantics, budget: u64) -> Run {
        let mut steps = 0;
        let len = u32::try_from(input.len()).unwrap_or(u32::MAX);
        let starts = if semantics == Semantics::Search { len } else { 0 };
        // Java keeps what it remembers for the whole search.
        let mut memo = vec![vec![false; input.len() + 1]; self.memos as usize];
        for start in 0..=starts {
            match self.run_at(input, start, semantics, budget, &mut steps, &mut memo) {
                None => return Run { matched: false, steps, exhausted: true },
                Some(true) => return Run { matched: true, steps, exhausted: false },
                Some(false) => {}
            }
        }
        Run { matched: false, steps, exhausted: false }
    }
}

/// Drops the entries of the stack down to and including the latest one that `is` picks, and
/// returns it. Marks set inside keep their values: the iterations they guard have ended.
fn cut(stack: &mut Vec<Entry>, is: impl Fn(&Entry) -> bool) -> Option<Entry> {
    let at = stack.iter().rposition(&is)?;
    let entry = stack[at];
    stack.truncate(at);
    Some(entry)
}

fn is_word(input: &[u8], at: Option<u32>) -> bool {
    at.and_then(|i| input.get(i as usize)).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

fn assert_holds(a: Assert, input: &[u8], pos: u32) -> bool {
    let len = input.len();
    let p = pos as usize;
    match a {
        Assert::Start => p == 0,
        Assert::End => p == len,
        Assert::EndOrNewline => p == len || (p + 1 == len && input[p] == b'\n'),
        Assert::LineStart => p == 0 || input[p - 1] == b'\n',
        Assert::LineEnd => p == len || input[p] == b'\n',
        Assert::Word | Assert::NotWord => {
            let before = is_word(input, pos.checked_sub(1));
            let after = is_word(input, Some(pos));
            (before != after) == (a == Assert::Word)
        }
    }
}

impl Compiler {
    fn emit(&mut self, inst: Inst) -> Option<u32> {
        if self.insts.len() >= MAX_PROGRAM {
            return None;
        }
        self.insts.push(inst);
        u32::try_from(self.insts.len() - 1).ok()
    }

    fn here(&self) -> u32 {
        u32::try_from(self.insts.len()).unwrap_or(u32::MAX)
    }

    fn patch(&mut self, at: u32, inst: Inst) {
        self.insts[at as usize] = inst;
    }

    fn node(&mut self, node: &Node, flags: &mut Flags) -> Option<()> {
        self.work += 1;
        if self.work > MAX_COMPILE_WORK {
            return None;
        }
        match node {
            Node::Empty => {}
            Node::Char(_) | Node::Any | Node::Class(..) | Node::Set(_) => {
                let s = set::of_node(node, self.dialect, flags.ignore_case, flags.dot_all)?;
                self.emit(Inst::Char(s))?;
            }
            Node::Seq(items) => {
                for item in items {
                    self.node(item, flags)?;
                }
            }
            Node::Alt(alternatives) => {
                let mut jumps = Vec::new();
                for (i, alternative) in alternatives.iter().enumerate() {
                    if i + 1 < alternatives.len() {
                        let split = self.emit(Inst::Split(0, 0))?;
                        let mut inner = *flags;
                        self.node(alternative, &mut inner)?;
                        jumps.push(self.emit(Inst::Jmp(0))?);
                        let next = self.here();
                        self.patch(split, Inst::Split(split + 1, next));
                    } else {
                        let mut inner = *flags;
                        self.node(alternative, &mut inner)?;
                    }
                }
                let end = self.here();
                for j in jumps {
                    self.patch(j, Inst::Jmp(end));
                }
            }
            Node::Group(kind, body) => {
                let mut inner = *flags;
                match kind {
                    Group::Capturing(..) | Group::NonCapturing => self.node(body, &mut inner)?,
                    Group::Flags(letters) => {
                        let mut inner = flags.with(letters)?;
                        self.node(body, &mut inner)?;
                    }
                    Group::Atomic => {
                        self.emit(Inst::AtomicStart)?;
                        self.node(body, &mut inner)?;
                        self.emit(Inst::AtomicEnd)?;
                    }
                    Group::Lookahead(negative) | Group::Lookbehind(negative) => {
                        let behind =
                            if matches!(kind, Group::Lookbehind(_)) { fixed_length(body)? } else { 0 };
                        let start = self.emit(Inst::LookStart { negative: *negative, behind, next: 0 })?;
                        let nested = self.nested;
                        self.nested |= behind > 0 || matches!(kind, Group::Lookbehind(_));
                        self.node(body, &mut inner)?;
                        self.nested = nested;
                        self.emit(Inst::LookEnd)?;
                        let next = self.here();
                        self.patch(start, Inst::LookStart { negative: *negative, behind, next });
                    }
                }
            }
            Node::Repeat(body, min, max, mode) => self.repeat(body, *min, *max, *mode, *flags)?,
            Node::Anchor(c) => {
                let a = match (c, flags.multiline) {
                    ('^', false) | ('A', _) => Assert::Start,
                    ('^', true) => Assert::LineStart,
                    ('$', true) => Assert::LineEnd,
                    ('$', false) if matches!(self.dialect, Dialect::JavaScript { .. }) => Assert::End,
                    ('$', false) | ('Z', _) => {
                        if self.dialect == Dialect::Python && *c == 'Z' {
                            Assert::End
                        } else {
                            Assert::EndOrNewline
                        }
                    }
                    ('z', _) => Assert::End,
                    ('b', _) => Assert::Word,
                    ('B', _) => Assert::NotWord,
                    _ => return None,
                };
                self.emit(Inst::Assert(a))?;
            }
            Node::Flags(letters) => *flags = flags.with(letters)?,
            Node::Backref(..) | Node::NamedBackref(_) => return None,
        }
        Some(())
    }

    fn repeat(&mut self, body: &Node, min: u32, max: Option<u32>, mode: Mode, flags: Flags) -> Option<()> {
        if mode == Mode::Possessive {
            self.emit(Inst::AtomicStart)?;
            self.repeat(body, min, max, Mode::Greedy, flags)?;
            self.emit(Inst::AtomicEnd)?;
            return Some(());
        }
        let lazy = mode == Mode::Reluctant;
        let empty = crate::tree::nullable(body);
        let group =
            matches!(body, Node::Group(Group::Capturing(..) | Group::NonCapturing | Group::Flags(_), _));
        let remember = self.dialect == Dialect::Java
            && group
            && !lazy
            && max.is_none()
            && !self.nested
            && !java_deterministic(body);
        let nested = self.nested;
        self.nested |= group;
        let done = self.repeat_body(body, min, max, lazy, empty, remember, flags);
        self.nested = nested;
        done
    }

    #[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
    fn repeat_body(
        &mut self,
        body: &Node,
        min: u32,
        max: Option<u32>,
        lazy: bool,
        empty: bool,
        remember: bool,
        flags: Flags,
    ) -> Option<()> {
        for _ in 0..min {
            let mut inner = flags;
            self.node(body, &mut inner)?;
        }
        match max {
            None => {
                // L: split(body, end); [mark]; body; [progress]; jmp L
                let mark = if empty {
                    self.marks += 1;
                    Some(self.marks - 1)
                } else {
                    None
                };
                let split = self.emit(Inst::Split(0, 0))?;
                if let Some(m) = mark {
                    self.emit(Inst::Mark(m))?;
                }
                let mut inner = flags;
                self.node(body, &mut inner)?;
                if let Some(m) = mark {
                    self.emit(Inst::Progress(m))?;
                }
                self.emit(Inst::Jmp(split))?;
                let end = self.here();
                let head = if remember {
                    self.memos += 1;
                    Inst::MemoSplit { exit: end, slot: self.memos - 1 }
                } else if lazy {
                    Inst::Split(end, split + 1)
                } else {
                    Inst::Split(split + 1, end)
                };
                self.patch(split, head);
            }
            Some(max) => {
                let mut splits = Vec::new();
                for _ in min..max {
                    splits.push(self.emit(Inst::Split(0, 0))?);
                    let mut inner = flags;
                    self.node(body, &mut inner)?;
                }
                let end = self.here();
                for s in splits {
                    self.patch(s, if lazy { Inst::Split(end, s + 1) } else { Inst::Split(s + 1, end) });
                }
            }
        }
        Some(())
    }
}

/// Whether Java reads a part of a pattern as matching in one way only, so that a repeated
/// group of it needs no remembering (`TreeInfo.deterministic` in `java.util.regex`): no
/// alternatives, optional parts or repetitions of varying count.
fn java_deterministic(node: &Node) -> bool {
    match node {
        Node::Alt(_) => false,
        Node::Seq(items) => items.iter().all(java_deterministic),
        Node::Group(_, body) => java_deterministic(body),
        Node::Repeat(body, min, max, _) => *max == Some(*min) && java_deterministic(body),
        _ => true,
    }
}

/// The number of characters a part of a pattern always matches, or `None` if it varies.
fn fixed_length(node: &Node) -> Option<u32> {
    match node {
        Node::Empty
        | Node::Anchor(_)
        | Node::Flags(_)
        | Node::Group(Group::Lookahead(_) | Group::Lookbehind(_), _) => Some(0),
        Node::Char(_) | Node::Any | Node::Class(..) | Node::Set(_) => Some(1),
        Node::Seq(items) => items.iter().map(fixed_length).sum(),
        Node::Alt(items) => {
            let first = fixed_length(items.first()?)?;
            items.iter().all(|i| fixed_length(i) == Some(first)).then_some(first)
        }
        Node::Group(_, body) => fixed_length(body),
        Node::Repeat(body, min, Some(max), _) if min == max => Some(fixed_length(body)? * min),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Flags, Program, Semantics};
    use crate::{Dialect, parse};

    fn run(pattern: &str, input: &str, semantics: Semantics) -> (bool, u64) {
        let node = parse(pattern, Dialect::Python).expect("pattern");
        let program = Program::new(&node, Dialect::Python, Flags::default()).expect("program");
        let r = program.run(input.as_bytes(), semantics, 10_000_000);
        (r.matched, r.steps)
    }

    #[test]
    fn matches_like_an_engine() {
        for (pattern, input, semantics, expected) in [
            ("abc", "abc", Semantics::Full, true),
            ("abc", "abcd", Semantics::Full, false),
            ("abc", "abcd", Semantics::Prefix, true),
            ("b", "abc", Semantics::Search, true),
            ("b", "abc", Semantics::Prefix, false),
            ("a|ab", "ab", Semantics::Full, true),
            ("(?>a|ab)c", "abc", Semantics::Full, false),
            ("a*+a", "aaa", Semantics::Full, false),
            ("a*a", "aaa", Semantics::Full, true),
            ("a(?=b)", "ab", Semantics::Prefix, true),
            ("a(?!b)", "ab", Semantics::Prefix, false),
            ("a(?!b)", "ac", Semantics::Prefix, true),
            ("(?<=a)b", "ab", Semantics::Search, true),
            ("(?<!a)b", "ab", Semantics::Search, false),
            ("^a$", "a", Semantics::Search, true),
            ("\\bfoo\\b", "a foo b", Semantics::Search, true),
            ("\\bfoo\\b", "afoob", Semantics::Search, false),
            ("(a*)*b", "aab", Semantics::Full, true),
            ("x{2,3}", "xxxx", Semantics::Full, false),
            ("x{2,3}", "xxx", Semantics::Full, true),
            ("x{2,}?y", "xxxy", Semantics::Full, true),
            ("(?i)ABC", "abc", Semantics::Full, true),
            ("[^a-c]+", "xyz", Semantics::Full, true),
        ] {
            assert_eq!(run(pattern, input, semantics).0, expected, "{pattern} on {input}");
        }
    }

    #[test]
    fn nested_repetition_takes_exponential_steps() {
        let short = run("(a+)+b", &"a".repeat(10), Semantics::Full).1;
        let long = run("(a+)+b", &"a".repeat(14), Semantics::Full).1;
        assert!(long > short * 10, "{short} {long}");
        let linear = run("a+b", &"a".repeat(14), Semantics::Full).1;
        assert!(linear < 100, "{linear}");
    }
}
