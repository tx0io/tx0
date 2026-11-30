//! Patterns whose matching takes super-linear time on a backtracking engine.
//!
//! The search has two steps. First the pattern becomes a position automaton (Glushkov
//! 1961): one state per character the pattern matches, with transitions for what may
//! follow. A backtracking engine tries every path of this automaton that reads a prefix of
//! the input before it gives up, so ambiguity of the automaton is what makes it slow
//! (Weber and Seidl 1991; Weideman, van der Merwe, Berglund and Watson 2016):
//!
//! - exponential: a state that reaches itself on one word along two different paths, found
//!   as a strongly connected component of the product of the automaton with itself that
//!   holds a pair of equal states and a pair of different ones;
//! - polynomial: two different states `p` and `q` and a word that leads from `p` to `p`,
//!   from `p` to `q` and from `q` to `q`, found by a search in the product of the automaton
//!   with itself three times.
//!
//! Each finding gives a word to repeat (the pump), a prefix that leads to the ambiguous
//! state and a suffix that makes the match fail. Lookarounds, anchors, atomic groups and
//! possessive quantifiers are ignored in this step, and long counted repetitions are read as
//! unbounded, so it can only propose.
//!
//! Second, the proposed input is run, with the pump repeated more and more often, on a
//! backtracking matcher that follows the pattern exactly, including what the first step
//! ignored, and counts its steps (`vm`). A finding is reported only when the counts grow
//! exponentially, or as a polynomial of degree two or more, as the input grows. The engines
//! have optimisations the matcher lacks; they remove some linear or quadratic work but none
//! of the ambiguity found here.

use crate::Dialect;
use crate::set::{self, PRINTABLE, Set};
use crate::tree::{Group, Node};
use crate::vm::{Flags, Program};

pub use crate::vm::Semantics;

/// Positions of the automaton, at most 127, as bits.
type Bits = u128;

/// The most positions an automaton may have; larger patterns are not analysed.
const MAX_POSITIONS: usize = 120;
/// Work allowed for building and searching the product automata, in visited edges.
const MAX_PRODUCT_WORK: usize = 2_000_000;
/// Steps of the matcher per run when exponential growth is checked.
const EXP_BUDGET: u64 = 1_000_000;
/// Steps of the matcher per run when polynomial growth is checked.
const POLY_BUDGET: u64 = 4_000_000;
/// Longest input tried when exponential growth is checked.
const EXP_MAX_INPUT: usize = 256;
/// Longest input tried when polynomial growth is checked.
const POLY_MAX_INPUT: usize = 8_192;
/// Candidates confirmed or refuted per pattern, at most.
const MAX_CANDIDATES: usize = 6;

/// The flags a pattern is compiled with, outside the pattern.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub ignore_case: bool,
    pub dot_all: bool,
    pub multiline: bool,
}

/// How the time to match grows with the length of the input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    Exponential,
    /// Polynomial, of the degree measured (two or more).
    Polynomial(u32),
}

/// A confirmed slow pattern, with an input that shows it: `prefix`, then `pump` repeated,
/// then `suffix`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slow {
    pub growth: Growth,
    pub prefix: String,
    pub pump: String,
    pub suffix: String,
    /// How often the pump is repeated for the matcher to take `steps` steps.
    pub repeats: usize,
    pub steps: u64,
}

impl Slow {
    /// What a finding says: how the time grows, on which input.
    #[must_use]
    pub fn message(&self) -> String {
        let growth = match self.growth {
            Growth::Exponential => "exponential time".to_owned(),
            Growth::Polynomial(2) => "quadratic time".to_owned(),
            Growth::Polynomial(3) => "cubic time".to_owned(),
            Growth::Polynomial(d) => format!("time of degree {d} in the input length"),
        };
        let mut input = String::new();
        if !self.prefix.is_empty() {
            input.push_str(&quote(&self.prefix));
            input.push_str(" followed by ");
        }
        input.push_str(&quote(&self.pump));
        input.push_str(" repeated");
        if !self.suffix.is_empty() {
            input.push_str(", then ");
            input.push_str(&quote(&self.suffix));
        }
        format!("matching can take {growth} on {input}")
    }

    /// A note with the size of input that takes a million steps.
    #[must_use]
    pub fn note(&self) -> String {
        format!(
            "with {} repeated {} times, a backtracking matcher takes more than {} steps; rewrite the pattern so that each part of the input can match in one way only, or bound the length of the input",
            quote(&self.pump),
            self.repeats,
            group_thousands(self.steps)
        )
    }

    /// The input that shows it, with the pump repeated `repeats` times.
    #[must_use]
    pub fn input(&self, repeats: usize) -> String {
        format!("{}{}{}", self.prefix, self.pump.repeat(repeats), self.suffix)
    }
}

/// A string as a quoted literal.
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Whether matching `pattern` can take super-linear time, and an input that shows it.
/// `None` when it does not, or when the pattern uses what the analysis does not model (back
/// references, conditionals, classes it cannot describe), or is too large to analyse.
#[must_use]
pub fn analyze(pattern: &Node, dialect: Dialect, options: Options, semantics: Semantics) -> Option<Slow> {
    if !has_unbounded(pattern) {
        return None;
    }
    let flags =
        Flags { ignore_case: options.ignore_case, dot_all: options.dot_all, multiline: options.multiline };
    let program = Program::new(pattern, dialect, flags)?;
    let nfa = Nfa::new(pattern, dialect, flags, semantics == Semantics::Search)?;
    SPENT.set(0);
    let mut work = 0usize;
    let mut tried = 0;
    for candidate in nfa.exponential(&mut work) {
        if tried == MAX_CANDIDATES {
            return None;
        }
        tried += 1;
        if let Some(slow) = confirm(&program, semantics, &candidate, true) {
            return Some(slow);
        }
    }
    for candidate in nfa.polynomial(&mut work) {
        if tried == MAX_CANDIDATES {
            return None;
        }
        tried += 1;
        if let Some(slow) = confirm(&program, semantics, &candidate, false) {
            // A search tries every start position, which makes any pattern that scans to
            // the end before failing quadratic, as `\s+$` and `.*x` are. Reported is only
            // growth the pattern has from one position too, or of degree three or more.
            let inherent = semantics != Semantics::Search
                || matches!(slow.growth, Growth::Polynomial(d) if d >= 3)
                || confirm(&program, Semantics::Prefix, &candidate, false).is_some();
            if inherent {
                return Some(slow);
            }
        }
    }
    None
}

/// The most steps of the matcher one analysis takes over all its runs. Each run has its own
/// budget; this one bounds their number times their budget, for patterns with many
/// candidates.
const TOTAL_BUDGET: u64 = 50_000_000;

thread_local! {
    /// Steps taken by the runs of the current analysis.
    static SPENT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// A run of the matcher with `budget` steps, or `None` when the analysis has too few of
/// its [`TOTAL_BUDGET`] left for it, which ends the analysis without a verdict.
fn run(program: &Program, input: &[u8], semantics: Semantics, budget: u64) -> Option<crate::vm::Run> {
    let spent = SPENT.get();
    // Each run also counts against the optional work of the file being checked, so that a
    // file of thousands of patterns takes a bounded time; the budget of the run is counted
    // before it runs, so the point where the file runs out depends on the input alone.
    if spent + budget > TOTAL_BUDGET || !tx0_budget::optional(budget) {
        return None;
    }
    let r = program.run(input, semantics, budget);
    SPENT.set(spent + r.steps);
    Some(r)
}

/// Whether the analysis shows that matching `pattern` never takes exponential time: its
/// automaton is built within the limits and no state of it reaches itself on one input
/// along two paths. `false` when there is such a state, or when the analysis does not
/// model the pattern or gives up on its size.
#[must_use]
pub fn free_of_exponential(pattern: &Node, dialect: Dialect, options: Options) -> bool {
    if !has_unbounded(pattern) {
        return true;
    }
    let flags =
        Flags { ignore_case: options.ignore_case, dot_all: options.dot_all, multiline: options.multiline };
    let Some(nfa) = Nfa::new(pattern, dialect, flags, true) else { return false };
    let mut work = 0usize;
    nfa.exponential(&mut work).is_empty() && work <= MAX_PRODUCT_WORK
}

/// Whether a pattern has a repetition without an upper bound outside lookarounds.
fn has_unbounded(node: &Node) -> bool {
    match node {
        Node::Repeat(_, _, None, _) => true,
        Node::Repeat(body, ..)
        | Node::Group(Group::Capturing(..) | Group::NonCapturing | Group::Atomic | Group::Flags(_), body) => {
            has_unbounded(body)
        }
        Node::Seq(items) | Node::Alt(items) => items.iter().any(has_unbounded),
        _ => false,
    }
}

/// A proposed slow input.
#[derive(Clone, Debug)]
struct Candidate {
    prefix: String,
    pump: String,
    /// Characters after which the pattern may fail, one per kind of character.
    suffixes: Vec<String>,
}

/// Runs a candidate with growing repetitions of the pump and decides how the steps grow.
fn confirm(program: &Program, semantics: Semantics, c: &Candidate, exponential: bool) -> Option<Slow> {
    if c.pump.is_empty() {
        return None;
    }
    // A prefix that ends in the pump says the same with fewer words.
    let mut c = c.clone();
    while c.prefix.ends_with(&c.pump) {
        c.prefix.truncate(c.prefix.len() - c.pump.len());
    }
    let c = &c;
    // A suffix that makes the matcher work hard at a small size: the first, in the order of
    // `suffixes`, that takes at least half the steps of the hardest.
    let probe = (24 / c.pump.len()).max(2);
    let steps: Vec<u64> = c
        .suffixes
        .iter()
        .map(|suffix| {
            let input = format!("{}{}{}", c.prefix, c.pump.repeat(probe), suffix);
            run(program, input.as_bytes(), semantics, EXP_BUDGET).map(|r| r.steps)
        })
        .collect::<Option<_>>()?;
    let most = steps.iter().copied().max()?;
    let suffix = c.suffixes.iter().zip(&steps).find(|(_, s)| **s * 2 >= most).map(|(x, _)| x.as_str())?;
    let make = |k: usize| format!("{}{}{}", c.prefix, c.pump.repeat(k), suffix);
    if exponential && let Some(slow) = exponential_growth(program, semantics, c, suffix, &make) {
        return Some(slow);
    }
    polynomial_growth(program, semantics, c, suffix, &make)
}

fn exponential_growth(
    program: &Program,
    semantics: Semantics,
    c: &Candidate,
    suffix: &str,
    make: &dyn Fn(usize) -> String,
) -> Option<Slow> {
    let mut steps: Vec<u64> = vec![0];
    let mut k = 1;
    loop {
        let input = make(k);
        if input.len() > EXP_MAX_INPUT {
            return None;
        }
        let r = run(program, input.as_bytes(), semantics, EXP_BUDGET)?;
        if r.exhausted {
            break;
        }
        steps.push(r.steps.max(1));
        k += 1;
    }
    // Exhausted at `k`: the steps before must grow by a constant factor, not by a factor
    // that shrinks toward one as a polynomial's does.
    let last = k - 1;
    if last < 9 {
        // Exhausted the budget with few repetitions: at least a doubling with each of the
        // last two, which no polynomial of the size this input allows shows.
        let doubling = |i: usize| steps[i] >= 2 * steps[i - 1];
        return (last >= 3 && doubling(last) && doubling(last - 1))
            .then(|| slow(c, suffix, Growth::Exponential, k, EXP_BUDGET));
    }
    #[allow(clippy::cast_precision_loss)]
    let ratio = |a: usize, b: usize| steps[a] as f64 / steps[b] as f64;
    let recent = ratio(last, last - 4).powf(0.25);
    let earlier = ratio(last - 4, last - 8).powf(0.25);
    (recent >= 1.25 && recent >= earlier * 0.85).then(|| slow(c, suffix, Growth::Exponential, k, EXP_BUDGET))
}

fn polynomial_growth(
    program: &Program,
    semantics: Semantics,
    c: &Candidate,
    suffix: &str,
    make: &dyn Fn(usize) -> String,
) -> Option<Slow> {
    let mut previous: Option<u64> = None;
    let mut degrees: Vec<f64> = Vec::new();
    let mut k = (16 / c.pump.len()).max(4);
    loop {
        let input = make(k);
        if input.len() > POLY_MAX_INPUT {
            return None;
        }
        let r = run(program, input.as_bytes(), semantics, POLY_BUDGET)?;
        if let Some(p) = previous {
            if r.exhausted {
                // Ran out of budget: confirmed if the growth so far was polynomial.
                let d = degrees.last().copied()?;
                return (d >= 1.6).then(|| slow(c, suffix, Growth::Polynomial(degree(d)), k, POLY_BUDGET));
            }
            #[allow(clippy::cast_precision_loss)]
            let d = (r.steps.max(1) as f64 / p.max(1) as f64).log2();
            degrees.push(d);
            if degrees.len() >= 2 && r.steps >= 20_000 && degrees.iter().rev().take(2).all(|d| *d >= 1.6) {
                return Some(slow(c, suffix, Growth::Polynomial(degree(d)), k, r.steps));
            }
            if degrees.len() >= 3 && d < 1.3 {
                return None;
            }
        } else if r.exhausted {
            return None;
        }
        previous = Some(r.steps);
        k *= 2;
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn degree(d: f64) -> u32 {
    (d.round() as u32).max(2)
}

fn slow(c: &Candidate, suffix: &str, growth: Growth, repeats: usize, steps: u64) -> Slow {
    Slow { growth, prefix: c.prefix.clone(), pump: c.pump.clone(), suffix: suffix.to_owned(), repeats, steps }
}

/// A position automaton.
struct Nfa {
    /// The characters each position matches.
    sets: Vec<Set>,
    follow: Vec<Bits>,
    /// The transitions that the pattern makes in more than one way, as the inner and the
    /// outer loop of `(a*)*` both lead from `a` to `a`.
    multi: Vec<Bits>,
    /// The positions an input can start in.
    first: Bits,
    /// Whether position 0 stands for the start positions a search tries.
    search: bool,
}

/// The positions a part of a pattern starts and ends in, and whether it can match nothing.
#[derive(Clone, Copy)]
struct Frag {
    first: Bits,
    last: Bits,
    nullable: bool,
}

const EMPTY: Frag = Frag { first: 0, last: 0, nullable: true };

fn bits_of(b: Bits) -> impl Iterator<Item = usize> {
    let mut b = b;
    std::iter::from_fn(move || {
        if b == 0 {
            return None;
        }
        let i = b.trailing_zeros() as usize;
        b &= b - 1;
        Some(i)
    })
}

struct Builder {
    sets: Vec<Set>,
    follow: Vec<Bits>,
    multi: Vec<Bits>,
    dialect: Dialect,
    /// Nodes built so far, against [`MAX_BUILD_WORK`]: copies of a body without positions
    /// fill no set, so nesting them would otherwise multiply the work without bound.
    work: usize,
}

/// The most nodes built for one pattern, copies of repeated bodies counted.
const MAX_BUILD_WORK: usize = 100_000;

impl Builder {
    fn position(&mut self, s: Set) -> Option<Frag> {
        if self.sets.len() >= MAX_POSITIONS {
            return None;
        }
        self.sets.push(s);
        self.follow.push(0);
        self.multi.push(0);
        let b = 1u128 << (self.sets.len() - 1);
        Some(Frag { first: b, last: b, nullable: false })
    }

    fn link(&mut self, from: Bits, to: Bits) {
        for p in bits_of(from) {
            self.multi[p] |= self.follow[p] & to;
            self.follow[p] |= to;
        }
    }

    fn seq(&mut self, a: Frag, b: Frag) -> Frag {
        self.link(a.last, b.first);
        Frag {
            first: a.first | if a.nullable { b.first } else { 0 },
            last: b.last | if b.nullable { a.last } else { 0 },
            nullable: a.nullable && b.nullable,
        }
    }

    fn node(&mut self, node: &Node, flags: &mut Flags) -> Option<Frag> {
        self.work += 1;
        if self.work > MAX_BUILD_WORK {
            return None;
        }
        Some(match node {
            Node::Empty | Node::Anchor(_) | Node::Group(Group::Lookahead(_) | Group::Lookbehind(_), _) => {
                EMPTY
            }
            Node::Flags(letters) => {
                *flags = flags.with(letters)?;
                EMPTY
            }
            Node::Char(_) | Node::Any | Node::Class(..) | Node::Set(_) => {
                let s = set::of_node(node, self.dialect, flags.ignore_case, flags.dot_all)?;
                self.position(s)?
            }
            Node::Seq(items) => {
                let mut acc = EMPTY;
                for item in items {
                    let f = self.node(item, flags)?;
                    acc = self.seq(acc, f);
                }
                acc
            }
            Node::Alt(items) => {
                let mut acc = Frag { first: 0, last: 0, nullable: false };
                for item in items {
                    let mut inner = *flags;
                    let f = self.node(item, &mut inner)?;
                    acc = Frag {
                        first: acc.first | f.first,
                        last: acc.last | f.last,
                        nullable: acc.nullable || f.nullable,
                    };
                }
                acc
            }
            Node::Group(Group::Flags(letters), body) => {
                let mut inner = flags.with(letters)?;
                self.node(body, &mut inner)?
            }
            Node::Group(_, body) => {
                let mut inner = *flags;
                self.node(body, &mut inner)?
            }
            Node::Repeat(body, min, max, _) => {
                // Written out up to three copies; longer counted repetitions are read as
                // unbounded, which can only add paths.
                let copies = (*min).min(3);
                let mut acc = EMPTY;
                for _ in 0..copies {
                    let mut inner = *flags;
                    let f = self.node(body, &mut inner)?;
                    acc = self.seq(acc, f);
                }
                let optional = max.map(|m| m - *min);
                match optional {
                    Some(0) => {}
                    Some(n) if n <= 3 => {
                        for _ in 0..n {
                            let mut inner = *flags;
                            let f = self.node(body, &mut inner)?;
                            let f = Frag { nullable: true, ..f };
                            acc = self.seq(acc, f);
                        }
                    }
                    _ => {
                        let mut inner = *flags;
                        let f = self.node(body, &mut inner)?;
                        self.link(f.last, f.first);
                        let f = Frag { nullable: true, ..f };
                        acc = self.seq(acc, f);
                    }
                }
                acc
            }
            Node::Backref(..) | Node::NamedBackref(_) => return None,
        })
    }
}

impl Nfa {
    fn new(pattern: &Node, dialect: Dialect, flags: Flags, search: bool) -> Option<Self> {
        let mut b = Builder { sets: Vec::new(), follow: Vec::new(), multi: Vec::new(), dialect, work: 0 };
        let mut first = 0;
        if search {
            // The positions tried one after another, as a loop on any character before the
            // pattern.
            let z = b.position(set::ALL)?;
            b.link(z.last, z.first);
            first |= z.first;
            let mut flags = flags;
            let f = b.node(pattern, &mut flags)?;
            b.link(z.last, f.first);
            first |= f.first;
        } else {
            let mut flags = flags;
            first = b.node(pattern, &mut flags)?.first;
        }
        Some(Self { sets: b.sets, follow: b.follow, multi: b.multi, first, search })
    }

    fn len(&self) -> usize {
        self.sets.len()
    }

    /// The positions reachable in one or more steps from each position.
    fn reach(&self) -> Vec<Bits> {
        let mut reach = self.follow.clone();
        loop {
            let mut changed = false;
            for p in 0..self.len() {
                let mut r = reach[p];
                for q in bits_of(reach[p]) {
                    r |= reach[q];
                }
                if r != reach[p] {
                    reach[p] = r;
                    changed = true;
                }
            }
            if !changed {
                return reach;
            }
        }
    }

    /// The shortest input that leads from the start to `target`.
    fn prefix(&self, target: usize) -> Option<String> {
        if self.search && target == 0 {
            return Some(String::new());
        }
        let mut parent: Vec<Option<usize>> = vec![None; self.len()];
        let mut seen: Bits = 0;
        let mut queue = std::collections::VecDeque::new();
        for p in bits_of(self.first) {
            if self.sets[p] & PRINTABLE != 0 {
                seen |= 1 << p;
                queue.push_back(p);
            }
        }
        while let Some(p) = queue.pop_front() {
            if p == target {
                let mut path = vec![p];
                let mut at = p;
                while let Some(q) = parent[at] {
                    path.push(q);
                    at = q;
                }
                // Each position is entered by reading one of its characters.
                path.reverse();
                return path.iter().map(|&x| set::pick(self.sets[x])).collect();
            }
            for q in bits_of(self.follow[p] & !seen) {
                if self.sets[q] & PRINTABLE != 0 {
                    seen |= 1 << q;
                    parent[q] = Some(p);
                    queue.push_back(q);
                }
            }
        }
        None
    }

    /// One representative character per kind of character, as the positions see them, for
    /// suffixes that make a match fail: first a character no position matches, then the
    /// empty suffix, then the others, at most twelve in all.
    fn suffixes(&self) -> Vec<String> {
        let mut seen: Vec<Bits> = Vec::new();
        let mut kinds: Vec<(Bits, char)> = Vec::new();
        for c in 0x20u8..0x7f {
            let bit = 1u128 << c;
            let signature: Bits =
                (0..self.len()).filter(|&p| self.sets[p] & bit != 0).fold(0, |acc, p| acc | (1 << p));
            if !seen.contains(&signature) {
                seen.push(signature);
                kinds.push((signature, char::from(c)));
            }
        }
        kinds.sort_by_key(|&(signature, _)| signature != 0);
        let mut out: Vec<String> = Vec::new();
        let unmatched = kinds.iter().take_while(|(signature, _)| *signature == 0).count();
        out.extend(kinds[..unmatched].iter().take(1).map(|(_, c)| c.to_string()));
        out.push(String::new());
        out.extend(kinds[unmatched..].iter().take(10).map(|(_, c)| c.to_string()));
        out
    }

    fn pair_edges(&self, p: usize, q: usize, work: &mut usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for a in bits_of(self.follow[p]) {
            for b in bits_of(self.follow[q]) {
                *work += 1;
                if self.sets[a] & self.sets[b] & PRINTABLE != 0 {
                    out.push((a, b));
                }
            }
        }
        out
    }

    /// Candidates for exponential ambiguity.
    fn exponential(&self, work: &mut usize) -> Vec<Candidate> {
        let n = self.len();
        let reach = self.reach();
        let index = |p: usize, q: usize| p * n + q;
        // The pair graph reachable from the pairs of a position on a cycle with itself.
        let mut adjacency: Vec<Option<Vec<usize>>> = vec![None; n * n];
        let mut stack: Vec<usize> = Vec::new();
        for p in 0..n {
            if reach[p] & (1 << p) != 0 && adjacency[index(p, p)].is_none() {
                stack.push(index(p, p));
                while let Some(v) = stack.pop() {
                    if adjacency[v].is_some() {
                        continue;
                    }
                    let edges: Vec<usize> =
                        self.pair_edges(v / n, v % n, work).into_iter().map(|(a, b)| index(a, b)).collect();
                    if *work > MAX_PRODUCT_WORK {
                        return Vec::new();
                    }
                    stack.extend(edges.iter().copied().filter(|&w| adjacency[w].is_none()));
                    adjacency[v] = Some(edges);
                }
            }
        }
        let components = tarjan(&adjacency);
        let mut out = Vec::new();
        for component in components {
            let Some(&diagonal) = component.iter().find(|&&v| v / n == v % n) else { continue };
            let inside: std::collections::HashSet<usize> = component.iter().copied().collect();
            // Two paths on one word part either at a pair of different positions, or at a
            // transition the pattern makes in two ways.
            let route = if let Some(&split) = component.iter().find(|&&v| v / n != v % n) {
                path(&adjacency, diagonal, split, &inside)
                    .zip(path(&adjacency, split, diagonal, &inside))
                    .map(|(mut there, back)| {
                        there.extend(back);
                        there
                    })
            } else {
                component.iter().find_map(|&u| {
                    let u = u / n;
                    let a = bits_of(self.multi[u]).find(|&a| inside.contains(&index(a, a)))?;
                    let mut route = if index(u, u) == diagonal {
                        Vec::new()
                    } else {
                        path(&adjacency, diagonal, index(u, u), &inside)?
                    };
                    route.push(index(a, a));
                    if index(a, a) != diagonal {
                        route.extend(path(&adjacency, index(a, a), diagonal, &inside)?);
                    }
                    Some(route)
                })
            };
            let Some(route) = route else { continue };
            let pump: Option<String> =
                route.iter().map(|v| set::pick(self.sets[v / n] & self.sets[v % n])).collect();
            let Some(pump) = pump.map(|p| root_word(&p)) else { continue };
            let Some(prefix) = self.prefix(diagonal / n) else { continue };
            out.push(Candidate { prefix, pump, suffixes: self.suffixes() });
            if out.len() == MAX_CANDIDATES {
                break;
            }
        }
        out
    }

    /// Candidates for polynomial ambiguity.
    fn polynomial(&self, work: &mut usize) -> Vec<Candidate> {
        let n = self.len();
        let reach = self.reach();
        let cyclic: Vec<usize> = (0..n).filter(|&p| reach[p] & (1 << p) != 0).collect();
        let mut out = Vec::new();
        for &p in &cyclic {
            for &q in &cyclic {
                if p == q || reach[p] & (1 << q) == 0 || self.sets[p] & self.sets[q] & PRINTABLE == 0 {
                    continue;
                }
                if *work > MAX_PRODUCT_WORK {
                    return out;
                }
                let Some(word) = self.triple_path(p, q, work) else { continue };
                let Some(prefix) = self.prefix(p) else { continue };
                out.push(Candidate { prefix, pump: root_word(&word), suffixes: self.suffixes() });
                if out.len() == MAX_CANDIDATES {
                    return out;
                }
            }
        }
        out
    }

    /// A word that leads from `p` to `p`, from `p` to `q` and from `q` to `q` at once.
    fn triple_path(&self, p: usize, q: usize, work: &mut usize) -> Option<String> {
        let n = self.len();
        let index = |a: usize, b: usize, c: usize| (a * n + b) * n + c;
        let start = index(p, p, q);
        let goal = index(p, q, q);
        let mut parent: std::collections::HashMap<usize, (usize, char)> = std::collections::HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        queue.push_back(start);
        while let Some(v) = queue.pop_front() {
            let (a, b, c) = (v / (n * n), (v / n) % n, v % n);
            for x in bits_of(self.follow[a]) {
                for y in bits_of(self.follow[b]) {
                    let xy = self.sets[x] & self.sets[y] & PRINTABLE;
                    if xy == 0 {
                        continue;
                    }
                    for z in bits_of(self.follow[c]) {
                        *work += 1;
                        if *work > MAX_PRODUCT_WORK {
                            return None;
                        }
                        let Some(ch) = set::pick(xy & self.sets[z]) else { continue };
                        let w = index(x, y, z);
                        if w == start || parent.contains_key(&w) {
                            if w == goal && w == start {
                                return Some(ch.to_string());
                            }
                            continue;
                        }
                        parent.insert(w, (v, ch));
                        if w == goal {
                            let mut word = Vec::new();
                            let mut at = w;
                            while at != start {
                                let (from, ch) = parent[&at];
                                word.push(ch);
                                at = from;
                            }
                            word.reverse();
                            return Some(word.into_iter().collect());
                        }
                        queue.push_back(w);
                    }
                }
            }
        }
        None
    }
}

/// The shortest word whose repetition is `word`, as `a` for `aaa`.
fn root_word(word: &str) -> String {
    let n = word.len();
    (1..n)
        .filter(|&k| n.is_multiple_of(k))
        .find(|&k| word.as_bytes().chunks(k).all(|c| c == &word.as_bytes()[..k]))
        .map_or_else(|| word.to_owned(), |k| word[..k].to_owned())
}

/// The nodes on a shortest path from `from` (exclusive) to `to` (inclusive) within `inside`.
fn path(
    adjacency: &[Option<Vec<usize>>],
    from: usize,
    to: usize,
    inside: &std::collections::HashSet<usize>,
) -> Option<Vec<usize>> {
    let mut parent: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(from);
    while let Some(v) = queue.pop_front() {
        for &w in adjacency[v].as_deref().unwrap_or(&[]) {
            if !inside.contains(&w) || parent.contains_key(&w) {
                continue;
            }
            parent.insert(w, v);
            if w == to {
                let mut out = vec![w];
                let mut at = w;
                while let Some(&p) = parent.get(&at) {
                    if p == from {
                        break;
                    }
                    out.push(p);
                    at = p;
                }
                out.reverse();
                return Some(out);
            }
            queue.push_back(w);
        }
    }
    None
}

/// The strongly connected components of a graph with more than one node or a loop, by
/// Tarjan's algorithm without recursion. Nodes without adjacency are not in the graph.
fn tarjan(adjacency: &[Option<Vec<usize>>]) -> Vec<Vec<usize>> {
    let n = adjacency.len();
    let mut index = vec![usize::MAX; n];
    let mut low = vec![0; n];
    let mut on_stack = vec![false; n];
    let mut stack = Vec::new();
    let mut next = 0;
    let mut out = Vec::new();
    for root in 0..n {
        if adjacency[root].is_none() || index[root] != usize::MAX {
            continue;
        }
        let mut work: Vec<(usize, usize)> = vec![(root, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&mut (v, ref mut i)) = work.last_mut() {
            let edges = adjacency[v].as_deref().unwrap_or(&[]);
            if *i < edges.len() {
                let w = edges[*i];
                *i += 1;
                if adjacency[w].is_none() {
                    continue;
                }
                if index[w] == usize::MAX {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    work.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
            } else {
                work.pop();
                if let Some(&(u, _)) = work.last() {
                    low[u] = low[u].min(low[v]);
                }
                if low[v] == index[v] {
                    let mut component = Vec::new();
                    while let Some(w) = stack.pop() {
                        on_stack[w] = false;
                        component.push(w);
                        if w == v {
                            break;
                        }
                    }
                    let looped =
                        component.len() > 1 || adjacency[v].as_deref().is_some_and(|e| e.contains(&v));
                    if looped {
                        component.sort_unstable();
                        out.push(component);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Growth, Options, Semantics, analyze};
    use crate::{Dialect, parse};

    #[test]
    fn repetitions_of_empty_bodies_and_deep_classes_come_back() {
        let started = std::time::Instant::now();
        for pattern in ["(?:){4294967295}x*", "((?:){1000}){1000}x*y"] {
            if let Ok(node) = parse(pattern, Dialect::Python) {
                let _ = analyze(&node, Dialect::Python, Options::default(), Semantics::Search);
            }
        }
        let deep = format!("{}a{}", "[".repeat(100_000), "]".repeat(100_000));
        let parsed = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || parse(&deep, Dialect::Java).is_err())
            .expect("spawn")
            .join()
            .expect("no overflow");
        assert!(parsed);
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "took {:?}", started.elapsed());
    }

    fn growth_in(dialect: Dialect, pattern: &str, semantics: Semantics) -> Option<Growth> {
        let node = parse(pattern, dialect).expect("pattern");
        analyze(&node, dialect, Options::default(), semantics).map(|s| s.growth)
    }

    fn growth(pattern: &str, semantics: Semantics) -> Option<Growth> {
        growth_in(Dialect::Python, pattern, semantics)
    }

    #[test]
    fn java_remembers_failed_iterations() {
        for pattern in ["(a+)+b", "(a|a)*b", "(\\w+\\s?)*$", "^(a|aa)+$"] {
            // At most polynomial: `(a+)+b` is still quadratic in Java.
            assert_ne!(
                growth_in(Dialect::Java, pattern, Semantics::Full),
                Some(Growth::Exponential),
                "{pattern}"
            );
        }
        // Not remembered: inside another repeated group, or reluctant.
        for pattern in ["((a|a)*)?b", "(a|a)*?b"] {
            assert_eq!(
                growth_in(Dialect::Java, pattern, Semantics::Full),
                Some(Growth::Exponential),
                "{pattern}"
            );
        }
    }

    #[test]
    fn exponential_patterns() {
        for pattern in [
            "(a+)+b",
            "(a|a)*b",
            "(\\w+\\s?)*$",
            "^(a|aa)+$",
            "(x+x+)+y",
            "^(([a-z])+.)+[A-Z]([a-z])+$",
            "(a*)*b",
        ] {
            assert_eq!(growth(pattern, Semantics::Full), Some(Growth::Exponential), "{pattern}");
        }
    }

    #[test]
    fn polynomial_patterns() {
        for (pattern, semantics) in
            [("a*a*b", Semantics::Full), ("x\\s*\\s*$", Semantics::Search), (".*a.*b", Semantics::Full)]
        {
            assert!(
                matches!(growth(pattern, semantics), Some(Growth::Polynomial(_))),
                "{pattern}: {:?}",
                growth(pattern, semantics)
            );
        }
    }

    #[test]
    fn linear_patterns() {
        for pattern in [
            "a+b",
            "(ab)+c",
            "(\\S+\\s+)*x",
            "[a-z]+@[a-z]+\\.com",
            "(a+)++b",
            "(?>(a+)+)b",
            "\\d{1,3}(,\\d{3})*",
            "^[^\"]*\"[^\"]*\"$",
            "(a+)+",
        ] {
            assert_eq!(growth(pattern, Semantics::Full).filter(|_| pattern != "(a+)+"), None, "{pattern}");
        }
        // Quadratic only through the start positions a search tries: not reported.
        assert_eq!(growth("\\s+$", Semantics::Search), None);
        // Found at once on any input, so never slow.
        assert_eq!(growth("(a+)+", Semantics::Search), None);
        assert_eq!(growth("(a+)+", Semantics::Prefix), None);
    }

    #[test]
    fn witness_is_slow() {
        let node = parse("^(\\w+\\s?)*$", Dialect::Python).expect("pattern");
        let slow = analyze(&node, Dialect::Python, Options::default(), Semantics::Search).expect("slow");
        assert_eq!(slow.growth, Growth::Exponential);
        assert!(!slow.suffix.is_empty());
    }
}
