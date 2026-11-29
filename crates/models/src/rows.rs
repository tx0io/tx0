//! The rows of a model file, version 2: the taint rows of [`crate::taint`] and rows of
//! behaviour, read and written back.

use std::fmt::{self, Write};

use tx0_summary::{Atom, IssueKind};

use crate::atom::{self, conj_text, parse_atom, parse_conj, path_text};
use crate::taint;

/// Who wrote a row, which decides precedence and which rules may use it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Provenance {
    /// Derived from signatures or annotations by a generator.
    Generated = 0,
    /// Written by hand.
    #[default]
    Written = 1,
    /// Written by hand and covered by a model test; the only rows default-tier rules use.
    Verified = 2,
}

impl Provenance {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Generated => "generated",
            Self::Written => "written",
            Self::Verified => "verified",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "generated" => Self::Generated,
            "written" => Self::Written,
            "verified" => Self::Verified,
            _ => return None,
        })
    }

    pub(crate) fn from_byte(b: u8) -> Self {
        match b {
            0 => Self::Generated,
            2 => Self::Verified,
            _ => Self::Written,
        }
    }
}

/// The call a row is about: `owner.method`, `owner.prefix*`, either with `/arity`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Selector {
    pub owner: String,
    /// Without a trailing `*`.
    pub method: String,
    pub prefix: bool,
    pub arity: Option<usize>,
}

impl Selector {
    /// Reads `owner.method/n`, split at the last dot.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (text, arity) = match text.rsplit_once('/') {
            Some((s, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                (s, Some(n.parse().ok()?))
            }
            _ => (text, None),
        };
        let (owner, method) = text.rsplit_once('.')?;
        if owner.is_empty() || (method.is_empty() && !text.ends_with(".*")) {
            return None;
        }
        let (method, prefix) = method.strip_suffix('*').map_or((method, false), |m| (m, true));
        Some(Self { owner: owner.to_owned(), method: method.to_owned(), prefix, arity })
    }

    /// Whether the selector names one function (or one per arity), so it can be a key of
    /// a pack, rather than a pattern.
    #[must_use]
    pub fn is_exact(&self) -> bool {
        !self.prefix && self.owner != "*"
    }

    /// Whether it matches a call of `owner.method` with `arity` arguments.
    #[must_use]
    pub fn matches(&self, owner: &str, method: &str, arity: usize) -> bool {
        (self.owner == "*" || self.owner == owner)
            && (if self.prefix { method.starts_with(&self.method) } else { method == self.method })
            && self.arity.is_none_or(|n| n == arity)
    }
}

impl fmt::Display for Selector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.owner, self.method)?;
        if self.prefix {
            f.write_str("*")?;
        }
        if let Some(n) = self.arity {
            write!(f, "/{n}")?;
        }
        Ok(())
    }
}

/// What a `resource` row says happens to the resource at its position.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum ResourceOp {
    /// `acquire=kind`: opened; the caller owns it.
    Acquire(String),
    /// `release=kind`: closed.
    Release(String),
    /// `takes=kind`: the callee keeps it, as a wrapping stream keeps the stream it wraps.
    Takes(String),
}

/// Something a function does that a `spec` row lists after `post:`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum PostItem {
    /// `ret=path`
    RetEquals(tx0_summary::AccessPath),
    /// `ret == null`
    RetNull,
    /// `ret != null`
    RetNonNull,
    /// `ret in [lo, hi]`, `ret >= lo`, ...
    RetRange(i64, i64),
    /// `fresh`: the result is a new object.
    Fresh,
}

/// A protocol: the states of an object of a type and what calls on it do to them, as a
/// finite automaton (`protocol` rows).
///
/// ```text
/// protocol javax.crypto.Cipher  states: New Init Done  start: New  new: getInstance
///          New -init*-> Init   Init -update*-> Init   Init -doFinal*-> Done   Done -init*-> Init
///          error: New -update*|doFinal*->
/// ```
///
/// A method name ending in `*` stands for every overload and every name with that prefix.
/// A call that no transition lists for the current state leaves the state as it is; an
/// `error:` transition makes the call a violation. `new:` lists the static methods that
/// return an object in the start state (constructors always do); `end:` the states an
/// object may be dropped in, all of them when it is left out.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Protocol {
    pub owner: String,
    pub states: Vec<String>,
    pub start: String,
    pub ends: Vec<String>,
    pub creators: Vec<String>,
    pub transitions: Vec<Transition>,
}

/// A transition of a [`Protocol`]: from a state, on a call of one of the methods, to a
/// state, or to an error when `to` is `None`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Transition {
    pub from: String,
    pub methods: Vec<String>,
    pub to: Option<String>,
}

impl Protocol {
    /// The state after calling `method` in state `from`: `Some(Some(to))` for a
    /// transition, `Some(None)` for an error, `None` when no transition lists the call.
    #[must_use]
    pub fn step(&self, from: &str, method: &str) -> Option<Option<&str>> {
        self.transitions
            .iter()
            .find(|t| t.from == from && t.methods.iter().any(|m| method_matches(m, method)))
            .map(|t| t.to.as_deref())
    }

    /// Whether a method name appears in some transition.
    #[must_use]
    pub fn mentions(&self, method: &str) -> bool {
        self.transitions.iter().any(|t| t.methods.iter().any(|m| method_matches(m, method)))
    }

    /// Whether an object may be dropped in `state`.
    #[must_use]
    pub fn may_end(&self, state: &str) -> bool {
        self.ends.is_empty() || self.ends.iter().any(|e| e == state)
    }
}

fn method_matches(pattern: &str, method: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => method.starts_with(prefix),
        None => pattern == method,
    }
}

fn parse_protocol(text: &str) -> atom::Result<Protocol> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let owner = (*words.get(1).ok_or("a protocol needs a type")?).to_owned();
    let mut p = Protocol {
        owner,
        states: Vec::new(),
        start: String::new(),
        ends: Vec::new(),
        creators: Vec::new(),
        transitions: Vec::new(),
    };
    let arrow = |w: &str| w.starts_with('-') && w.ends_with("->") && w.len() > 3;
    let methods = |w: &str| -> Vec<String> { w[1..w.len() - 2].split('|').map(str::to_owned).collect() };
    let mut i = 2;
    let mut list: Option<&str> = None;
    while i < words.len() {
        let w = words[i];
        match w {
            "states:" | "end:" | "new:" => list = Some(w),
            "start:" => {
                (*words.get(i + 1).ok_or("`start:` needs a state")?).clone_into(&mut p.start);
                list = None;
                i += 1;
            }
            "error:" => {
                let (Some(from), Some(on)) = (words.get(i + 1), words.get(i + 2)) else {
                    return Err("`error:` needs a state and `-method->`".into());
                };
                if !arrow(on) {
                    return Err("`error:` needs a state and `-method->`".into());
                }
                p.transitions.push(Transition { from: (*from).to_owned(), methods: methods(on), to: None });
                list = None;
                i += 2;
            }
            _ if words.get(i + 1).is_some_and(|n| arrow(n)) => {
                let to = words.get(i + 2).ok_or("a transition needs a target state")?;
                p.transitions.push(Transition {
                    from: w.to_owned(),
                    methods: methods(words[i + 1]),
                    to: Some((*to).to_owned()),
                });
                list = None;
                i += 2;
            }
            _ => match list {
                Some("states:") => p.states.push(w.to_owned()),
                Some("end:") => p.ends.push(w.to_owned()),
                Some(_) => p.creators.extend(w.split(',').filter(|c| !c.is_empty()).map(str::to_owned)),
                None => return Err(format!("`{w}` is not part of a protocol")),
            },
        }
        i += 1;
    }
    let known = |s: &str| p.states.iter().any(|x| x == s);
    if p.states.is_empty() || !known(&p.start) {
        return Err("a protocol needs `states:` and a `start:` among them".into());
    }
    if p.transitions.is_empty() {
        return Err("a protocol needs transitions".into());
    }
    for t in &p.transitions {
        if !known(&t.from) || t.to.as_deref().is_some_and(|to| !known(to)) {
            return Err(format!("a transition from `{}` names a state the protocol does not list", t.from));
        }
        if t.methods.iter().any(String::is_empty) {
            return Err("a transition names an empty method".into());
        }
    }
    if let Some(e) = p.ends.iter().find(|e| !known(e)) {
        return Err(format!("`end:` names `{e}`, which the protocol does not list"));
    }
    Ok(p)
}

fn protocol_text(p: &Protocol, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "protocol {} states: {} start: {}", p.owner, p.states.join(" "), p.start)?;
    if !p.ends.is_empty() {
        write!(f, " end: {}", p.ends.join(" "))?;
    }
    if !p.creators.is_empty() {
        write!(f, " new: {}", p.creators.join(","))?;
    }
    for t in &p.transitions {
        match &t.to {
            Some(to) => write!(f, " {} -{}-> {to}", t.from, t.methods.join("|"))?,
            None => write!(f, " error: {} -{}->", t.from, t.methods.join("|"))?,
        }
    }
    Ok(())
}

/// One row of behaviour or taint.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Rule {
    /// `nullable SEL return [unless=ATOM]`: the result can be null, unless the atom holds.
    Nullable { sel: Selector, unless: Option<Atom> },
    /// `nonnull SEL return [ensures=ATOMS] [throws-if=ATOM]`: the result is never null; on
    /// return the atoms hold; it throws instead of returning when the atom holds.
    NonNull { sel: Selector, ensures: Vec<Atom>, throws_if: Option<Atom> },
    /// `resource SEL POS acquire=K|release=K|takes=K [subtypes]`.
    Resource { sel: Selector, pos: tx0_summary::AccessPath, op: ResourceOp, subtypes: bool },
    /// `range SEL return [lo, hi]`.
    Range { sel: Selector, lo: i64, hi: i64 },
    /// `pure SEL [except=a,b(arg0:T)]`: no side effects; the listed methods excepted.
    Pure { sel: Selector, except: Vec<String> },
    /// `lock SEL receiver acquire|release`.
    Lock { sel: Selector, pos: tx0_summary::AccessPath, acquire: bool },
    /// `spec SEL pre: ATOMS post: ITEMS latent=KIND when: ATOMS || ATOMS`.
    Spec { sel: Selector, pre: Vec<Atom>, post: Vec<PostItem>, latent: Option<(IssueKind, Vec<Vec<Atom>>)> },
    /// A row of [`crate::taint`], unchanged.
    Taint(taint::Line),
    /// `protocol TYPE states: ... start: S ...`, see [`Protocol`].
    Protocol(Protocol),
    /// One transition of a protocol on one method, as [`expand_protocols`] writes it for
    /// compiling: in state `from`, a call moves the receiver to `to`, or is a violation.
    Transition { sel: Selector, protocol: String, from: String, to: Option<String> },
}

impl Rule {
    /// The selector, `None` for the taint lines that have none.
    #[must_use]
    pub fn selector(&self) -> Option<Selector> {
        match self {
            Self::Nullable { sel, .. }
            | Self::NonNull { sel, .. }
            | Self::Resource { sel, .. }
            | Self::Range { sel, .. }
            | Self::Pure { sel, .. }
            | Self::Lock { sel, .. }
            | Self::Spec { sel, .. }
            | Self::Transition { sel, .. } => Some(sel.clone()),
            Self::Taint(taint::Line::Row(r)) => Some(Selector {
                owner: r.owner.clone(),
                method: r.method.clone(),
                prefix: r.prefix,
                arity: r.arity,
            }),
            Self::Taint(_) | Self::Protocol(_) => None,
        }
    }

    /// The group of rows of which hand-written ones replace generated ones for the same
    /// selector.
    #[must_use]
    pub fn group(&self) -> u8 {
        match self {
            Self::Nullable { .. } | Self::NonNull { .. } => 0,
            Self::Resource { .. } => 1,
            Self::Range { .. } => 2,
            Self::Pure { .. } => 3,
            Self::Lock { .. } => 4,
            Self::Spec { .. } => 5,
            Self::Taint(_) => 6,
            Self::Protocol(_) | Self::Transition { .. } => 7,
        }
    }
}

/// A row with where it came from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    pub rule: Rule,
    pub provenance: Provenance,
    /// The line it starts on, from one.
    pub line: usize,
}

/// The lines of a model file before the rows: `package NAME VERSION` and `lang LANG`.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Header {
    pub package: String,
    pub version: String,
    pub lang: String,
}

/// A row that cannot be read or compiled, with its line, from one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CompileError {
    /// The index of the text among those compiled together.
    pub file: usize,
    pub line: usize,
    pub message: String,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for CompileError {}

const OPTION_KEYS: [&str; 8] =
    ["unless=", "ensures=", "throws-if=", "acquire=", "release=", "takes=", "except=", "subtypes"];

/// Splits `words... key=value key=value` into the leading words and the options, where a
/// value runs to the next option (values may contain spaces, as atoms do).
fn options(text: &str) -> (Vec<&str>, Vec<(&str, &str)>) {
    let mut starts: Vec<(usize, &str)> = Vec::new();
    let bytes = text.as_bytes();
    for (i, _) in text.char_indices() {
        if i > 0 && !bytes[i - 1].is_ascii_whitespace() {
            continue;
        }
        if let Some(key) = OPTION_KEYS.iter().find(|k| {
            text[i..].starts_with(*k)
                && (k.ends_with('=') || text[i + k.len()..].chars().next().is_none_or(char::is_whitespace))
        }) {
            starts.push((i, key));
        }
    }
    let head_end = starts.first().map_or(text.len(), |s| s.0);
    let head = text[..head_end].split_whitespace().collect();
    let mut opts = Vec::new();
    for (n, &(at, key)) in starts.iter().enumerate() {
        let end = starts.get(n + 1).map_or(text.len(), |s| s.0);
        opts.push((key.trim_end_matches('='), text[at + key.len()..end].trim()));
    }
    (head, opts)
}

fn issue_kind(text: &str) -> IssueKind {
    match text {
        "NullDeref" => IssueKind::NullDeref,
        "UseAfterFree" => IssueKind::UseAfterFree,
        "DoubleFree" => IssueKind::DoubleFree,
        "DivZero" => IssueKind::DivZero,
        "OutOfBounds" => IssueKind::OutOfBounds,
        "Overflow" => IssueKind::Overflow,
        "Leak" => IssueKind::Leak,
        "TypestateViolation" => IssueKind::TypestateViolation,
        other => match other.strip_prefix("TaintedSink:") {
            Some(kind) => IssueKind::TaintedSink(kind.into()),
            None => IssueKind::Other(other.into()),
        },
    }
}

fn issue_text(kind: &IssueKind) -> String {
    match kind {
        IssueKind::NullDeref => "NullDeref".into(),
        IssueKind::UseAfterFree => "UseAfterFree".into(),
        IssueKind::DoubleFree => "DoubleFree".into(),
        IssueKind::DivZero => "DivZero".into(),
        IssueKind::OutOfBounds => "OutOfBounds".into(),
        IssueKind::Overflow => "Overflow".into(),
        IssueKind::Leak => "Leak".into(),
        IssueKind::TypestateViolation => "TypestateViolation".into(),
        IssueKind::TaintedSink(k) => format!("TaintedSink:{k}"),
        IssueKind::Other(k) => k.to_string(),
    }
}

fn parse_post(text: &str) -> atom::Result<Vec<PostItem>> {
    let mut out = Vec::new();
    for item in text.split("&&").map(str::trim) {
        if item == "fresh" {
            out.push(PostItem::Fresh);
            continue;
        }
        if let Some(path) = item.strip_prefix("ret=") {
            out.push(PostItem::RetEquals(atom::parse_path(path)?));
            continue;
        }
        // `ret ...` as an atom over the result.
        let a = parse_atom(&item.replacen("ret", "return", 1))
            .map_err(|_| format!("`{item}` is not a post item"))?;
        let ret = tx0_summary::AccessPath::root(tx0_summary::Root::Return(0));
        out.push(match a {
            Atom::Null(p) if p == ret => PostItem::RetNull,
            Atom::NonNull(p) if p == ret => PostItem::RetNonNull,
            Atom::Range { path, lo, hi } if path == ret => PostItem::RetRange(lo, hi),
            _ => return Err(format!("`{item}` is not a post item")),
        });
    }
    Ok(out)
}

fn post_text(items: &[PostItem]) -> String {
    items
        .iter()
        .map(|i| match i {
            PostItem::RetEquals(p) => format!("ret={}", path_text(p)),
            PostItem::RetNull => "ret == null".into(),
            PostItem::RetNonNull => "ret != null".into(),
            PostItem::RetRange(lo, hi) => {
                let a = Atom::Range {
                    path: tx0_summary::AccessPath::root(tx0_summary::Root::Return(0)),
                    lo: *lo,
                    hi: *hi,
                };
                atom::atom_text(&a).unwrap_or_default().replacen("return", "ret", 1)
            }
            PostItem::Fresh => "fresh".into(),
        })
        .collect::<Vec<_>>()
        .join(" && ")
}

fn one_atom(text: &str) -> atom::Result<Atom> {
    let mut atoms = parse_conj(text)?;
    if atoms.len() != 1 {
        return Err(format!("`{text}` must be one atom"));
    }
    Ok(atoms.remove(0))
}

fn need_return(words: &[&str]) -> atom::Result<()> {
    match words {
        ["return"] => Ok(()),
        _ => Err("expected the position `return`".into()),
    }
}

/// Reads the row in `text`, a line without its comment, with continuation lines joined.
#[allow(clippy::too_many_lines)] // One arm per kind of row.
fn parse_rule(text: &str) -> atom::Result<Rule> {
    let kind = text.split_whitespace().next().unwrap_or("");
    if taint::LINE_KINDS.contains(&kind) {
        return taint::parse_line(text).map(Rule::Taint).map_err(str::to_owned);
    }
    if kind == "spec" {
        return parse_spec(text);
    }
    if kind == "protocol" {
        return parse_protocol(text).map(Rule::Protocol);
    }
    let (head, opts) = options(text);
    let sel_text = head.get(1).ok_or("a row needs a selector")?;
    let sel = Selector::parse(sel_text).ok_or("a selector is `owner.method`")?;
    let rest = &head[2..];
    let opt = |key: &str| opts.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let allow = |keys: &[&str]| -> atom::Result<()> {
        match opts.iter().find(|(k, _)| !keys.contains(k)) {
            Some((k, _)) => Err(format!("`{k}` does not apply to `{kind}`")),
            None => Ok(()),
        }
    };
    match kind {
        "nullable" => {
            need_return(rest)?;
            allow(&["unless"])?;
            let unless = opt("unless").map(one_atom).transpose()?;
            if let Some(a) = &unless
                && atom::negate(a).is_none()
            {
                return Err("`unless=` takes one atom that has an exact negation".into());
            }
            Ok(Rule::Nullable { sel, unless })
        }
        "nonnull" => {
            need_return(rest)?;
            allow(&["ensures", "throws-if"])?;
            let ensures = opt("ensures").map(parse_conj).transpose()?.unwrap_or_default();
            let throws_if = opt("throws-if").map(one_atom).transpose()?;
            if let Some(a) = &throws_if
                && atom::negate(a).is_none()
            {
                return Err("`throws-if=` takes one atom that has an exact negation".into());
            }
            Ok(Rule::NonNull { sel, ensures, throws_if })
        }
        "resource" => {
            let [pos] = rest else { return Err("expected one position".into()) };
            allow(&["acquire", "release", "takes", "subtypes"])?;
            let resource_ops: Vec<ResourceOp> = opts
                .iter()
                .filter_map(|(k, v)| match *k {
                    "acquire" => Some(ResourceOp::Acquire((*v).to_owned())),
                    "release" => Some(ResourceOp::Release((*v).to_owned())),
                    "takes" => Some(ResourceOp::Takes((*v).to_owned())),
                    _ => None,
                })
                .collect();
            let [op] = resource_ops.as_slice() else {
                return Err("expected one of `acquire=`, `release=`, `takes=`".into());
            };
            let k = match op {
                ResourceOp::Acquire(k) | ResourceOp::Release(k) | ResourceOp::Takes(k) => k,
            };
            if k.is_empty() || k.contains(char::is_whitespace) {
                return Err("a resource kind is one word".into());
            }
            Ok(Rule::Resource {
                sel,
                pos: atom::parse_path(pos)?,
                op: op.clone(),
                subtypes: opts.iter().any(|(k, _)| *k == "subtypes"),
            })
        }
        "range" => {
            allow(&[])?;
            let joined = rest.join(" ");
            let interval = joined.strip_prefix("return").ok_or("expected the position `return`")?.trim();
            match parse_atom(&format!("return in {interval}"))? {
                Atom::Range { lo, hi, .. } => Ok(Rule::Range { sel, lo, hi }),
                _ => Err("expected `[lo, hi]`".into()),
            }
        }
        "pure" => {
            if !rest.is_empty() {
                return Err("`pure` takes no position".into());
            }
            allow(&["except"])?;
            let except = opt("except").map_or_else(Vec::new, split_except);
            Ok(Rule::Pure { sel, except })
        }
        "lock" => {
            allow(&[])?;
            let [pos, what] = rest else {
                return Err("expected a position and `acquire` or `release`".into());
            };
            let acquire = match *what {
                "acquire" => true,
                "release" => false,
                _ => return Err("expected `acquire` or `release`".into()),
            };
            Ok(Rule::Lock { sel, pos: atom::parse_path(pos)?, acquire })
        }
        "protocol" => unreachable!("read before"),
        _ => Err("unknown row".into()),
    }
}

/// Splits `a,b(arg0:Charset, arg1:int),c` at the commas outside parentheses.
fn split_except(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(text[start..i].trim().to_owned());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim().to_owned());
    out.retain(|s| !s.is_empty());
    out
}

fn parse_spec(text: &str) -> atom::Result<Rule> {
    let mut words = text.split_whitespace();
    words.next();
    let sel = Selector::parse(words.next().ok_or("a row needs a selector")?)
        .ok_or("a selector is `owner.method`")?;
    let at = |key: &str| text.find(key);
    let (pre_at, post_at, latent_at, when_at) = (at(" pre:"), at(" post:"), at(" latent="), at(" when:"));
    let section = |start: Option<usize>, key: &str| -> Option<&str> {
        let start = start? + key.len();
        let ends = [pre_at, post_at, latent_at, when_at];
        let end = ends.iter().flatten().filter(|&&e| e >= start).min().copied().unwrap_or(text.len());
        Some(text[start..end].trim())
    };
    let pre = section(pre_at, " pre:").map(parse_conj).transpose()?.unwrap_or_default();
    let post = section(post_at, " post:").map(parse_post).transpose()?.unwrap_or_default();
    let latent = match latent_at {
        Some(_) => {
            let kind = section(latent_at, " latent=").ok_or("expected a latent kind")?;
            let when = section(when_at, " when:").ok_or("a latent issue needs `when:`")?;
            let disjuncts = when.split("||").map(parse_conj).collect::<atom::Result<Vec<_>>>()?;
            Some((issue_kind(kind), disjuncts))
        }
        None if when_at.is_some() => return Err("`when:` needs `latent=`".into()),
        None => None,
    };
    if pre.is_empty() && post.is_empty() && latent.is_none() {
        return Err("a spec needs `pre:`, `post:` or `latent=`".into());
    }
    Ok(Rule::Spec { sel, pre, post, latent })
}

/// Writes the row back as one line that reads as an equal row.
impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let atom = |a: &Atom| atom::atom_text(a).map_err(|_| fmt::Error);
        match self {
            Self::Nullable { sel, unless } => {
                write!(f, "nullable {sel} return")?;
                if let Some(a) = unless {
                    write!(f, " unless={}", atom(a)?)?;
                }
                Ok(())
            }
            Self::NonNull { sel, ensures, throws_if } => {
                write!(f, "nonnull {sel} return")?;
                if !ensures.is_empty() {
                    write!(f, " ensures={}", conj_text(ensures).map_err(|_| fmt::Error)?)?;
                }
                if let Some(a) = throws_if {
                    write!(f, " throws-if={}", atom(a)?)?;
                }
                Ok(())
            }
            Self::Resource { sel, pos, op, subtypes } => {
                let (k, v) = match op {
                    ResourceOp::Acquire(v) => ("acquire", v),
                    ResourceOp::Release(v) => ("release", v),
                    ResourceOp::Takes(v) => ("takes", v),
                };
                write!(f, "resource {sel} {} {k}={v}", path_text(pos))?;
                if *subtypes {
                    f.write_str(" subtypes")?;
                }
                Ok(())
            }
            Self::Range { sel, lo, hi } => write!(f, "range {sel} return [{lo}, {hi}]"),
            Self::Pure { sel, except } => {
                write!(f, "pure {sel}")?;
                if !except.is_empty() {
                    write!(f, " except={}", except.join(","))?;
                }
                Ok(())
            }
            Self::Lock { sel, pos, acquire } => {
                write!(f, "lock {sel} {} {}", path_text(pos), if *acquire { "acquire" } else { "release" })
            }
            Self::Spec { sel, pre, post, latent } => {
                write!(f, "spec {sel}")?;
                if !pre.is_empty() {
                    write!(f, " pre: {}", conj_text(pre).map_err(|_| fmt::Error)?)?;
                }
                if !post.is_empty() {
                    write!(f, " post: {}", post_text(post))?;
                }
                if let Some((kind, when)) = latent {
                    let when: Vec<String> = when
                        .iter()
                        .map(|c| conj_text(c))
                        .collect::<atom::Result<_>>()
                        .map_err(|_| fmt::Error)?;
                    write!(f, " latent={} when: {}", issue_text(kind), when.join(" || "))?;
                }
                Ok(())
            }
            Self::Taint(line) => line.fmt(f),
            Self::Protocol(p) => protocol_text(p, f),
            Self::Transition { sel, protocol, from, to } => {
                write!(f, "# {protocol}: {from} -{sel}-> {}", to.as_deref().unwrap_or("error"))
            }
        }
    }
}

/// The transitions of the protocols among `rows`, one row per method name and state, for
/// compiling into summaries of the methods. Constructors and `new:` methods are not listed:
/// they create objects rather than move them.
#[must_use]
pub fn expand_protocols(rows: &[Row]) -> Vec<Row> {
    let mut out = Vec::new();
    for row in rows {
        let Rule::Protocol(p) = &row.rule else { continue };
        for t in &p.transitions {
            for m in &t.methods {
                let (method, prefix) = m.strip_suffix('*').map_or((m.as_str(), false), |x| (x, true));
                let sel = Selector { owner: p.owner.clone(), method: method.to_owned(), prefix, arity: None };
                out.push(Row {
                    rule: Rule::Transition {
                        sel,
                        protocol: p.owner.clone(),
                        from: t.from.clone(),
                        to: t.to.clone(),
                    },
                    provenance: row.provenance,
                    line: row.line,
                });
            }
        }
    }
    out
}

/// Reads a model file: the header, then rows. A line that starts with white space
/// continues the row above.
///
/// # Errors
///
/// The first line that cannot be read.
pub fn parse(text: &str, file: usize) -> Result<(Header, Vec<Row>), CompileError> {
    let mut header = Header::default();
    let mut rows = Vec::new();
    let mut provenance = Provenance::default();
    // (first line, joined text)
    let mut pending: Option<(usize, String)> = None;
    let err = |line: usize, message: String| CompileError { file, line, message };
    let flush = |pending: &mut Option<(usize, String)>,
                 rows: &mut Vec<Row>,
                 provenance: Provenance|
     -> Result<(), CompileError> {
        if let Some((line, text)) = pending.take() {
            let rule = parse_rule(&text).map_err(|m| err(line, m))?;
            rows.push(Row { rule, provenance, line });
        }
        Ok(())
    };
    for (i, raw) in text.lines().enumerate() {
        let number = i + 1;
        let line = raw.split('#').next().unwrap_or("");
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            match &mut pending {
                Some((_, text)) => {
                    text.push(' ');
                    text.push_str(line.trim());
                    continue;
                }
                None => return Err(err(number, "a continuation line needs a row above".into())),
            }
        }
        flush(&mut pending, &mut rows, provenance)?;
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["package", name, version] => {
                (*name).clone_into(&mut header.package);
                (*version).clone_into(&mut header.version);
            }
            ["lang", lang] => (*lang).clone_into(&mut header.lang),
            ["provenance", p] => {
                provenance = Provenance::parse(p).ok_or_else(|| err(number, "unknown provenance".into()))?;
            }
            _ => pending = Some((number, line.trim().to_owned())),
        }
    }
    flush(&mut pending, &mut rows, provenance)?;
    Ok((header, rows))
}

/// Writes a header and rows as a model file that [`parse`] reads back to equal rows.
#[must_use]
pub fn render(header: &Header, rows: &[Row]) -> String {
    let mut out = String::new();
    if !header.package.is_empty() {
        let _ = writeln!(out, "package {} {}", header.package, header.version);
    }
    if !header.lang.is_empty() {
        let _ = writeln!(out, "lang {}", header.lang);
    }
    let mut current = Provenance::default();
    for row in rows {
        if row.provenance != current {
            let _ = writeln!(out, "provenance {}", row.provenance.name());
            current = row.provenance;
        }
        out.push_str(&row.rule.to_string());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "package jdk-models 21.0.1
lang java

provenance generated
nullable   java.util.Map.get                  return   unless=arg0 == null
nonnull    java.util.Objects.requireNonNull    return   ensures=arg0!=null  throws-if=arg0==null
resource   java.io.FileInputStream.<init>      return   acquire=file
resource   java.io.Closeable.close             receiver release=file  subtypes
range      java.lang.String.length             return   [0, 2147483647]
pure       java.lang.String.*                  except=getBytes(arg0:Charset),intern

provenance written
spec       java.util.List.get   pre: arg0 >= 0 && arg0 < len(receiver)  post: ret=elem(receiver)
           latent=OutOfBounds when: arg0 < 0 || arg0 >= len(receiver)
lock       java.util.concurrent.locks.Lock.lock    receiver acquire
sink       os/exec.Command   arg0 command   # a taint row
input-type net/http.Request
";

    #[test]
    fn rows_read_back_from_their_text() {
        let (header, rows) = parse(SAMPLE, 0).unwrap();
        assert_eq!(
            header,
            Header { package: "jdk-models".into(), version: "21.0.1".into(), lang: "java".into() }
        );
        assert_eq!(rows.len(), 10);
        assert_eq!(rows[0].provenance, Provenance::Generated);
        assert_eq!(rows[6].provenance, Provenance::Written);
        assert_eq!(rows[6].line, 13);
        let text = render(&header, &rows);
        let (h2, again) = parse(&text, 0).unwrap();
        assert_eq!(h2, header);
        let strip = |rows: &[Row]| rows.iter().map(|r| (r.rule.clone(), r.provenance)).collect::<Vec<_>>();
        assert_eq!(strip(&again), strip(&rows));
        assert_eq!(render(&h2, &again), text);
        let Rule::Pure { except, .. } = &rows[5].rule else { panic!() };
        assert_eq!(except, &["getBytes(arg0:Charset)", "intern"]);
        let Rule::Spec { latent: Some((IssueKind::OutOfBounds, when)), pre, .. } = &rows[6].rule else {
            panic!()
        };
        assert_eq!((pre.len(), when.len()), (2, 2));
    }

    #[test]
    fn bad_rows_name_their_line() {
        for (text, line) in [
            ("nullable a.b arg0", 1),
            ("lang java\nresource a.b return acquire=file release=file", 2),
            ("range a.b return [3, 1]", 1),
            ("nonnull a.b return throws-if=arg0 in [0, 3]", 1),
            ("spec a.b when: arg0 == null", 1),
            ("  latent=Leak when: arg0 == null", 1),
            ("protocol javax.crypto.Cipher states: New", 1),
            ("protocol javax.crypto.Cipher states: New start: New New -init-> Gone", 1),
            ("frobnicate a.b", 1),
            ("provenance maybe", 1),
            ("sink a.b arg0 nothing", 1),
        ] {
            let e = parse(text, 3).unwrap_err();
            assert_eq!((e.file, e.line), (3, line), "{text}: {e}");
        }
    }
}
