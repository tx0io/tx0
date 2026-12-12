//! Models: what library calls do with data that comes from outside, as lines of text.
//!
//! A model file has one row per line; `#` starts a comment. Every row names a call by a
//! selector, `owner.method`, where the owner is a type as the language pack names it
//! (`net/http.Request`, `Statement`), a package path for a function (`os/exec`), or `*` for
//! any receiver. A method ending in `*` matches every method with that prefix, and a
//! selector may end in `/n` to match only calls with `n` arguments. Constructors are the
//! method `<init>`, conversions to a type the method `<convert>`.
//!
//! ```text
//! input-type   net/http.Request              # a parameter of this type carries input
//! input-annotation RequestParam              # so does a parameter with this annotation
//! input-global flask.request                # so does a module variable or superglobal
//! source       os.Getenv                     # the result is input
//! sink         os/exec.Command   arg0  command
//! sink         fmt.Fprintf       args1 html  if:arg0=net/http.ResponseWriter
//! sink         os/exec.Command   args1 command  if:arg0:const=sh,bash
//! sanitize     strconv.Atoi      all         # the result is clean for these kinds
//! sanitize     String.replace*   log  when=\n,\r
//! guard        strings.HasPrefix arg0 path   # a checked value is clean afterwards
//! propagate    strings.*         args -> return
//! clean        net/http.Request.Context      # the result carries nothing
//! returns      net/http.Request.URL  net/url.URL
//! disarm       net/http.Header.Set   html  if:arg0:const=Content-Type  if:arg1:const-without=html
//! ```
//!
//! A row on a field, `owner.field` without arguments, applies where the field is read:
//! `clean` makes the value carry nothing, `sanitize` clean for its kinds, and `guard` with
//! the position `receiver` makes a comparison of the field in a condition, as
//! `u.Host != ""`, a check of the value it was read from.
//!
//! A row may end in conditions on arguments, all of which must hold: `if:arg0=Type` when
//! the argument has that type, `if:arg0:const=a,b` when it is one of those constant
//! strings, `if:arg0:const-without=x` when it is a constant without `x`, and
//! `if:arg0:verbs=s,v` when it is not a constant or a format string with one of the verbs,
//! and `if:arg0:sql` when it is built from pieces of which a constant reads as SQL or, on a
//! receiver of unknown type, any value other than such text, `if:arg0:sql-text` when it is
//! such text on any receiver, a `str`, or a parameter or call result named for SQL text, and
//! `if:arg0:text` when it may be text: anything but a fresh object or array or the awaited
//! result of a call.
//!
//! Positions are `arg0`, `arg1`, ..., `args` (every argument), `args1` (every argument from
//! the second on), `receiver` and `return`. Kinds are listed in [`Kinds`].

use std::collections::HashMap;
use std::fmt;

/// Kinds of sinks, as a bit set. A sanitizer removes some of them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Kinds(pub u16);

impl Kinds {
    pub const NONE: Self = Self(0);
    pub const SQL: Self = Self(1);
    pub const COMMAND: Self = Self(1 << 1);
    pub const PATH: Self = Self(1 << 2);
    pub const URL: Self = Self(1 << 3);
    pub const REDIRECT: Self = Self(1 << 4);
    pub const HTML: Self = Self(1 << 5);
    pub const LDAP: Self = Self(1 << 6);
    pub const XPATH: Self = Self(1 << 7);
    pub const LOG: Self = Self(1 << 8);
    pub const DESERIALIZE: Self = Self(1 << 9);
    pub const HEADER: Self = Self(1 << 10);
    pub const CODE: Self = Self(1 << 11);
    pub const NOSQL: Self = Self(1 << 12);
    pub const ALL: Self = Self((1 << 13) - 1);

    const NAMES: [(&'static str, Self); 13] = [
        ("sql", Self::SQL),
        ("command", Self::COMMAND),
        ("path", Self::PATH),
        ("url", Self::URL),
        ("redirect", Self::REDIRECT),
        ("html", Self::HTML),
        ("ldap", Self::LDAP),
        ("xpath", Self::XPATH),
        ("log", Self::LOG),
        ("deserialize", Self::DESERIALIZE),
        ("header", Self::HEADER),
        ("code", Self::CODE),
        ("nosql", Self::NOSQL),
    ];

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Parses `sql,path` or `all`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut out = Self::NONE;
        for part in text.split(',') {
            if part == "all" {
                out = Self::ALL;
                continue;
            }
            out = out.union(Self::NAMES.iter().find(|(n, _)| *n == part)?.1);
        }
        Some(out)
    }
}

impl fmt::Display for Kinds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for (name, kind) in Self::NAMES {
            if self.contains(kind) {
                if !first {
                    f.write_str(",")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }
        Ok(())
    }
}

/// A position in a call.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pos {
    Arg(u16),
    /// Every argument from this one on.
    ArgsFrom(u16),
    Receiver,
    Return,
}

impl Pos {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "receiver" => Self::Receiver,
            "return" => Self::Return,
            "args" => Self::ArgsFrom(0),
            _ => {
                if let Some(n) = text.strip_prefix("args") {
                    Self::ArgsFrom(n.parse().ok()?)
                } else {
                    Self::Arg(text.strip_prefix("arg")?.parse().ok()?)
                }
            }
        })
    }

    /// Whether the position covers argument `i`.
    #[must_use]
    pub fn covers_arg(self, i: usize) -> bool {
        match self {
            Self::Arg(n) => usize::from(n) == i,
            Self::ArgsFrom(n) => i >= usize::from(n),
            Self::Receiver | Self::Return => false,
        }
    }
}

/// What a row says a matching call does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Action {
    /// The result is input.
    Source,
    /// The values at the position reach a sink of these kinds.
    Sink(Pos, Kinds),
    /// The result carries what the receiver and the arguments carry, clean for these kinds,
    /// if some constant argument contains one of `when` (or always, if `when` is empty).
    Sanitize(Kinds, Vec<String>),
    /// The value at the position has been checked: it is clean for these kinds wherever it
    /// is used.
    Guard(Pos, Kinds),
    Propagate(Vec<Pos>, Pos),
    /// The result carries nothing.
    Clean,
    /// The type of the result.
    Returns(String),
    /// The body that makes the call has no sinks of these kinds, as a handler that sets a
    /// content type other than HTML writes no page.
    Disarm(Kinds),
}

/// One row of a model file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    pub owner: String,
    /// Without a trailing `*`.
    pub method: String,
    pub prefix: bool,
    pub arity: Option<usize>,
    pub action: Action,
    /// The row applies only if all of these hold.
    pub conditions: Vec<Condition>,
}

/// A condition on an argument, see the [module documentation](self).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Condition {
    /// `if:arg0=Type`: the argument has this type.
    Type(u16, String),
    /// `if:arg0:const=a,b`: the argument is one of these constant strings.
    Const(u16, Vec<String>),
    /// `if:arg0:const-without=html`: the argument is a constant string without this text,
    /// in any case.
    ConstWithout(u16, String),
    /// `if:arg0:verbs=s,v`: the argument is not a constant, or a format string with one of
    /// these verbs, such as `%s`.
    Verbs(u16, Vec<String>),
    /// `if:arg0:sql`: the argument is text built from pieces of which a constant reads as
    /// SQL, or, on a receiver of no known type, any value but other text.
    Sql(u16),
    /// `if:arg0:sql-text`: the argument is text of an SQL query whatever the receiver: built
    /// from pieces of which a constant reads as SQL, a constant that does, a value of type
    /// `str`, a parameter named `query` or for SQL (`sql` in its name), or the result of a
    /// function named for SQL. A statement object of a query builder is none.
    SqlText(u16),
    /// `if:arg0:text`: the argument may be text: anything but a fresh object or array, or
    /// the awaited result of a call, which a response serializes as JSON.
    Text(u16),
}

impl Condition {
    fn parse(text: &str) -> Option<Self> {
        let rest = text.strip_prefix("if:arg")?;
        if let Some(n) = rest.strip_suffix(":sql-text") {
            return Some(Self::SqlText(n.parse().ok()?));
        }
        if let Some(n) = rest.strip_suffix(":sql") {
            return Some(Self::Sql(n.parse().ok()?));
        }
        if let Some(n) = rest.strip_suffix(":text") {
            return Some(Self::Text(n.parse().ok()?));
        }
        if let Some((n, list)) = rest.split_once(":const=") {
            return Some(Self::Const(n.parse().ok()?, list.split(',').map(str::to_owned).collect()));
        }
        if let Some((n, text)) = rest.split_once(":const-without=") {
            return Some(Self::ConstWithout(n.parse().ok()?, text.to_ascii_lowercase()));
        }
        if let Some((n, list)) = rest.split_once(":verbs=") {
            return Some(Self::Verbs(n.parse().ok()?, list.split(',').map(str::to_owned).collect()));
        }
        let (n, ty) = rest.split_once('=')?;
        Some(Self::Type(n.parse().ok()?, ty.to_owned()))
    }
}

impl Row {
    fn matches(&self, owner: &str, method: &str, arity: usize) -> bool {
        (self.owner == "*" || self.owner == owner)
            && (if self.prefix { method.starts_with(&self.method) } else { method == self.method })
            && self.arity.is_none_or(|n| n == arity)
    }
}

/// The models of one language, indexed by method name.
#[derive(Debug, Default)]
pub struct Models {
    rows: Vec<Row>,
    by_method: HashMap<String, Vec<u32>>,
    by_prefix: Vec<u32>,
    input_types: Vec<String>,
    input_annotations: Vec<String>,
    input_globals: Vec<String>,
}

/// A row that could not be read, with its line number, starting at one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// Splits `owner.method/n` at the last dot.
fn selector(text: &str) -> Option<(String, String, bool, Option<usize>)> {
    let (text, arity) = match text.rsplit_once('/') {
        Some((s, n)) if n.bytes().all(|b| b.is_ascii_digit()) && !n.is_empty() => (s, Some(n.parse().ok()?)),
        _ => (text, None),
    };
    let (owner, method) = text.rsplit_once('.')?;
    let (method, prefix) = match method.strip_suffix('*') {
        Some(m) => (m, true),
        None => (method, false),
    };
    Some((owner.to_owned(), method.to_owned(), prefix, arity))
}

/// One line of a model file, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    InputType(String),
    InputAnnotation(String),
    InputGlobal(String),
    Row(Row),
}

/// The words that start the lines of this module.
pub const LINE_KINDS: [&str; 11] = [
    "input-type",
    "input-annotation",
    "input-global",
    "source",
    "sink",
    "sanitize",
    "guard",
    "propagate",
    "clean",
    "returns",
    "disarm",
];

/// Reads one line, without its comment and not empty.
///
/// # Errors
///
/// What is wrong with the line.
pub fn parse_line(line: &str) -> Result<Line, &'static str> {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words.first() {
        None => return Err("unknown row"),
        Some(&"input-type") if words.len() == 2 => return Ok(Line::InputType(words[1].to_owned())),
        Some(&"input-annotation") if words.len() == 2 => {
            return Ok(Line::InputAnnotation(words[1].to_owned()));
        }
        Some(&"input-global") if words.len() == 2 => return Ok(Line::InputGlobal(words[1].to_owned())),
        _ => {}
    }
    let Some(&sel) = words.get(1) else { return Err("a row needs a selector") };
    let Some((owner, method, prefix, arity)) = selector(sel) else {
        return Err("a selector is `owner.method`");
    };
    let mut rest = &words[2..];
    let mut conditions = Vec::new();
    while let Some((last, init)) = rest.split_last()
        && last.starts_with("if:")
    {
        conditions.push(Condition::parse(last).ok_or("unknown condition")?);
        rest = init;
    }
    let action = match (words[0], rest) {
        ("source", []) => Action::Source,
        ("clean", []) => Action::Clean,
        ("sink", [pos, kinds]) => Action::Sink(
            Pos::parse(pos).ok_or("unknown position")?,
            Kinds::parse(kinds).ok_or("unknown kind")?,
        ),
        ("guard", [pos, kinds]) => Action::Guard(
            Pos::parse(pos).ok_or("unknown position")?,
            Kinds::parse(kinds).ok_or("unknown kind")?,
        ),
        ("sanitize", [kinds, when @ ..]) if when.len() <= 1 => {
            let kinds = Kinds::parse(kinds).ok_or("unknown kind")?;
            let when = match when {
                [w] => w.strip_prefix("when=").ok_or("expected `when=`")?.split(',').map(unescape).collect(),
                _ => Vec::new(),
            };
            Action::Sanitize(kinds, when)
        }
        ("propagate", [from @ .., "->", to]) if !from.is_empty() => {
            let from = from
                .iter()
                .map(|p| Pos::parse(p).ok_or("unknown position"))
                .collect::<Result<Vec<_>, _>>()?;
            Action::Propagate(from, Pos::parse(to).ok_or("unknown position")?)
        }
        ("returns", [ty]) => Action::Returns((*ty).to_owned()),
        ("disarm", [kinds]) => Action::Disarm(Kinds::parse(kinds).ok_or("unknown kind")?),
        _ => return Err("unknown row"),
    };
    Ok(Line::Row(Row { owner, method, prefix, arity, action, conditions }))
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Arg(n) => write!(f, "arg{n}"),
            Self::ArgsFrom(0) => f.write_str("args"),
            Self::ArgsFrom(n) => write!(f, "args{n}"),
            Self::Receiver => f.write_str("receiver"),
            Self::Return => f.write_str("return"),
        }
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Type(n, ty) => write!(f, "if:arg{n}={ty}"),
            Self::Const(n, list) => write!(f, "if:arg{n}:const={}", list.join(",")),
            Self::ConstWithout(n, text) => write!(f, "if:arg{n}:const-without={text}"),
            Self::Verbs(n, list) => write!(f, "if:arg{n}:verbs={}", list.join(",")),
            Self::Sql(n) => write!(f, "if:arg{n}:sql"),
            Self::SqlText(n) => write!(f, "if:arg{n}:sql-text"),
            Self::Text(n) => write!(f, "if:arg{n}:text"),
        }
    }
}

impl Row {
    /// The selector as a model file writes it.
    #[must_use]
    pub fn selector(&self) -> String {
        let star = if self.prefix { "*" } else { "" };
        match self.arity {
            Some(n) => format!("{}.{}{star}/{n}", self.owner, self.method),
            None => format!("{}.{}{star}", self.owner, self.method),
        }
    }
}

/// The row as a model file writes it; reading it back gives an equal row.
impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sel = self.selector();
        match &self.action {
            Action::Source => write!(f, "source {sel}")?,
            Action::Clean => write!(f, "clean {sel}")?,
            Action::Sink(pos, kinds) => write!(f, "sink {sel} {pos} {kinds}")?,
            Action::Guard(pos, kinds) => write!(f, "guard {sel} {pos} {kinds}")?,
            Action::Sanitize(kinds, when) => {
                write!(f, "sanitize {sel} {kinds}")?;
                if !when.is_empty() {
                    let when: Vec<String> =
                        when.iter().map(|w| w.replace('\n', "\\n").replace('\r', "\\r")).collect();
                    write!(f, " when={}", when.join(","))?;
                }
            }
            Action::Propagate(from, to) => {
                f.write_str("propagate ")?;
                f.write_str(&sel)?;
                for p in from {
                    write!(f, " {p}")?;
                }
                write!(f, " -> {to}")?;
            }
            Action::Returns(ty) => write!(f, "returns {sel} {ty}")?,
            Action::Disarm(kinds) => write!(f, "disarm {sel} {kinds}")?,
        }
        // Conditions are read from the end.
        for c in self.conditions.iter().rev() {
            write!(f, " {c}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputType(t) => write!(f, "input-type {t}"),
            Self::InputAnnotation(t) => write!(f, "input-annotation {t}"),
            Self::InputGlobal(t) => write!(f, "input-global {t}"),
            Self::Row(row) => row.fmt(f),
        }
    }
}

impl Models {
    /// Reads model files, in order.
    ///
    /// # Errors
    ///
    /// The first row that cannot be read, with the index of its text.
    pub fn parse(texts: &[&str]) -> Result<Self, (usize, ModelError)> {
        let mut models = Self::default();
        for (i, text) in texts.iter().enumerate() {
            models.add(text).map_err(|e| (i, e))?;
        }
        Ok(models)
    }

    fn add(&mut self, text: &str) -> Result<(), ModelError> {
        for (number, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let parsed = parse_line(line)
                .map_err(|message| ModelError { line: number + 1, message: message.to_owned() })?;
            self.push(parsed);
        }
        Ok(())
    }

    /// Adds one line, as if it followed the lines read so far.
    pub fn push(&mut self, line: Line) {
        match line {
            Line::InputType(t) => self.input_types.push(t),
            Line::InputAnnotation(t) => self.input_annotations.push(t),
            Line::InputGlobal(t) => self.input_globals.push(t),
            Line::Row(row) => {
                let index = u32::try_from(self.rows.len()).unwrap_or(u32::MAX);
                if row.prefix {
                    self.by_prefix.push(index);
                } else {
                    self.by_method.entry(row.method.clone()).or_default().push(index);
                }
                self.rows.push(row);
            }
        }
    }

    /// Every row, in the order of the files.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The types, annotations and globals that carry input, in the order of the files.
    #[must_use]
    pub fn inputs(&self) -> (&[String], &[String], &[String]) {
        (&self.input_types, &self.input_annotations, &self.input_globals)
    }
    /// The rows that match a call named `key`, `owner.method`, with `arity` arguments.
    pub fn matching<'m>(&'m self, key: &str, arity: usize, out: &mut Vec<&'m Row>) {
        let Some((owner, method)) = key.rsplit_once('.') else { return };
        if let Some(rows) = self.by_method.get(method) {
            out.extend(
                rows.iter().map(|&i| &self.rows[i as usize]).filter(|r| r.matches(owner, method, arity)),
            );
        }
        out.extend(
            self.by_prefix
                .iter()
                .map(|&i| &self.rows[i as usize])
                .filter(|r| r.matches(owner, method, arity)),
        );
    }

    /// The type of the result of a call or a field read named `key`.
    #[must_use]
    pub fn returns(&self, key: &str, arity: usize) -> Option<&str> {
        let mut rows = Vec::new();
        self.matching(key, arity, &mut rows);
        rows.iter().find_map(|r| match &r.action {
            Action::Returns(t) => Some(t.as_str()),
            _ => None,
        })
    }

    /// Whether a parameter of this type carries input.
    #[must_use]
    pub fn is_input_type(&self, ty: &str) -> bool {
        self.input_types.iter().any(|t| t == ty)
    }

    /// Whether a parameter with this annotation carries input.
    #[must_use]
    pub fn is_input_annotation(&self, name: &str) -> bool {
        self.input_annotations.iter().any(|t| t == name)
    }

    /// Whether a read of the global with this name, as the language pack names it, is input,
    /// as Flask's `request` or PHP's `$_GET` are.
    #[must_use]
    pub fn is_input_global(&self, name: &str) -> bool {
        self.input_globals.iter().any(|t| t == name)
    }

    /// Whether any global is input.
    #[must_use]
    pub fn has_input_globals(&self) -> bool {
        !self.input_globals.is_empty()
    }
}

fn unescape(text: &str) -> String {
    text.replace("\\n", "\n").replace("\\r", "\r")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_read_and_matched() {
        let models = Models::parse(&[r"
input-type net/http.Request
sink os/exec.Command arg0 command   # a comment
sanitize String.replace* log when=\n,\r
propagate strings.* args -> return
returns net/http.Request.URL net/url.URL
"])
        .expect("valid models");
        assert!(models.is_input_type("net/http.Request"));
        let mut rows = Vec::new();
        models.matching("os/exec.Command", 1, &mut rows);
        assert_eq!(rows[0].action, Action::Sink(Pos::Arg(0), Kinds::COMMAND));
        rows.clear();
        models.matching("String.replaceAll", 2, &mut rows);
        assert_eq!(rows[0].action, Action::Sanitize(Kinds::LOG, vec!["\n".into(), "\r".into()]));
        rows.clear();
        models.matching("strings.ToLower", 1, &mut rows);
        assert_eq!(rows.len(), 1);
        assert_eq!(models.returns("net/http.Request.URL", 0), Some("net/url.URL"));
        assert!(Models::parse(&["sink a.b arg0 nothing"]).is_err());
    }
}
