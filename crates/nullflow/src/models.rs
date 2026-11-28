//! Library models of nullness, as rows of text in the syntax of models v2 (design.md 9.1),
//! restricted to what this analysis reads, so that a pack converts to the compiled format
//! of `tx0-models` line by line once it exists.
//!
//! ```text
//! package python-stdlib 3.12
//! lang python
//!
//! nullable   re.match           return
//! nullable   *.get              return   args=1   provenance=generated
//! nonnull    os.getcwd          return
//! deref      os.path.join       arg0
//! ```
//!
//! - `nullable` says the function returns null on some path (`MaybeNull`), `nonnull` that
//!   it never does, `deref argN` that it throws if its `N`th argument (from 0, receiver not
//!   counted) is null.
//! - A selector is the qualified name the language gives the call, such as `re.match` or
//!   `Map.get`. `*.name` matches a method of that name on a receiver of unknown type; such
//!   rows are weak and should carry `args=` to narrow them.
//! - `args=N` restricts the row to calls with exactly `N` arguments.
//! - `provenance=verified` (the default for hand-written rows) or `generated`. Rules of
//!   the default tier use only verified rows.
//! - `#` starts a comment.

use std::collections::HashMap;
use std::fmt;

use crate::{CallInfo, Nullness, Source};

/// What a row says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowKind {
    Nullable,
    NonNull,
    /// Dereferences the argument at this position.
    Deref(u16),
}

/// One row of a model table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    pub kind: RowKind,
    pub selector: String,
    pub args: Option<usize>,
    pub verified: bool,
    /// The line of the row, from 1.
    pub line: usize,
}

/// A model table: rows by selector.
#[derive(Clone, Debug, Default)]
pub struct ModelTable {
    pub package: String,
    pub lang: String,
    rows: HashMap<String, Vec<Row>>,
}

/// A line that is not a row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ModelError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ModelError {}

impl ModelTable {
    /// Parses the text of one or more tables into one; the header of the first wins.
    ///
    /// # Errors
    ///
    /// On the first line that is not a header, a row or a comment.
    pub fn parse(texts: &[&str]) -> Result<Self, ModelError> {
        let mut table = Self::default();
        for text in texts {
            table.add(text)?;
        }
        Ok(table)
    }

    fn add(&mut self, text: &str) -> Result<(), ModelError> {
        for (i, raw) in text.lines().enumerate() {
            let line = i + 1;
            let content = raw.split('#').next().unwrap_or("").trim();
            if content.is_empty() {
                continue;
            }
            let err = |message: String| ModelError { line, message };
            let words: Vec<&str> = content.split_whitespace().collect();
            match words[0] {
                "package" => {
                    if self.package.is_empty() {
                        self.package = words[1..].join(" ");
                    }
                    continue;
                }
                "lang" => {
                    if self.lang.is_empty() {
                        words.get(1).copied().unwrap_or_default().clone_into(&mut self.lang);
                    }
                    continue;
                }
                _ => {}
            }
            let [kind, selector, what, options @ ..] = words.as_slice() else {
                return Err(err(format!("expected `kind selector what`, found `{content}`")));
            };
            let kind = match (*kind, *what) {
                ("nullable", "return") => RowKind::Nullable,
                ("nonnull", "return") => RowKind::NonNull,
                ("deref", arg) => match arg.strip_prefix("arg").and_then(|n| n.parse::<u16>().ok()) {
                    Some(n) => RowKind::Deref(n),
                    None => return Err(err(format!("expected `argN`, found `{arg}`"))),
                },
                (k, w) => return Err(err(format!("unknown row `{k} {w}`"))),
            };
            let mut row = Row { kind, selector: (*selector).to_owned(), args: None, verified: true, line };
            for option in options {
                match option.split_once('=') {
                    Some(("args", n)) => {
                        row.args = Some(n.parse().map_err(|_| err(format!("bad argument count `{n}`")))?);
                    }
                    Some(("provenance", "verified")) => row.verified = true,
                    Some(("provenance", "generated")) => row.verified = false,
                    _ => return Err(err(format!("unknown option `{option}`"))),
                }
            }
            if selector.is_empty() || selector.ends_with('.') {
                return Err(err(format!("bad selector `{selector}`")));
            }
            self.rows.entry(row.selector.clone()).or_default().push(row);
        }
        Ok(())
    }

    /// The rows for a selector that apply to a call with `arity` arguments.
    pub fn rows(&self, selector: &str, arity: usize) -> impl Iterator<Item = &Row> {
        self.rows.get(selector).into_iter().flatten().filter(move |r| r.args.is_none_or(|a| a == arity))
    }

    /// What the table says of a call of `selector` with `arity` arguments, using only
    /// verified rows unless `generated` is set.
    #[must_use]
    pub fn call(&self, selector: &str, arity: usize, generated: bool) -> Option<CallInfo> {
        let mut info = CallInfo { source: Source::Model, name: display(selector), ..CallInfo::default() };
        let mut any = false;
        for row in self.rows(selector, arity).filter(|r| r.verified || generated) {
            any = true;
            match row.kind {
                RowKind::Nullable => info.ret = Nullness::MaybeNull,
                RowKind::NonNull => info.ret = Nullness::NonNull,
                RowKind::Deref(n) => info.derefs.push((n, 0)),
            }
        }
        info.derefs.sort_unstable();
        any.then_some(info)
    }

    /// Every row, sorted by selector and line.
    #[must_use]
    pub fn all_rows(&self) -> Vec<&Row> {
        let mut out: Vec<&Row> = self.rows.values().flatten().collect();
        out.sort_by(|a, b| a.selector.cmp(&b.selector).then(a.line.cmp(&b.line)));
        out
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.values().map(Vec::len).sum()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// How a selector reads in a message: `*.get` as `get`.
fn display(selector: &str) -> String {
    selector.strip_prefix("*.").unwrap_or(selector).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_parse_and_narrow_by_arity() {
        let t = ModelTable::parse(&[
            "package p 1\nlang python\nnullable re.match return\n# c\nnullable *.get return args=1 provenance=generated\nderef os.path.join arg0\n",
        ])
        .unwrap();
        assert_eq!(t.package, "p 1");
        assert_eq!(t.lang, "python");
        assert_eq!(t.len(), 3);
        assert_eq!(t.call("re.match", 2, false).unwrap().ret, Nullness::MaybeNull);
        assert!(t.call("*.get", 1, false).is_none());
        assert_eq!(t.call("*.get", 1, true).unwrap().name, "get");
        assert!(t.call("*.get", 2, true).is_none());
        assert_eq!(t.call("os.path.join", 3, false).unwrap().derefs, vec![(0, 0)]);
    }

    #[test]
    fn bad_rows_are_errors_with_their_line() {
        let e = ModelTable::parse(&["lang x\nnullable a.b param\n"]).unwrap_err();
        assert_eq!(e.line, 2);
        assert!(ModelTable::parse(&["nullable a.b return args=x\n"]).is_err());
        assert!(ModelTable::parse(&["deref a.b argx\n"]).is_err());
    }
}
