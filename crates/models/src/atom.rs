//! Access paths and atoms as model rows write them.
//!
//! ```text
//! receiver  arg0  return  global:os.Args        roots
//! arg0.name  arg0[]  arg0.*                     a field, some element, what a pointer points to
//! arg0.a.b.c.d.**                               cut: "or anything reached from here"
//! arg0 == null   arg0 != null   arg0 == return
//! arg1 >= 0   arg1 < 10   arg1 in [0, 9]   len(arg0) > 0   len(arg0) in [1, 8]
//! arg1 < len(receiver)   arg0 - arg1 <= 3       differences
//! state(receiver) == Init   tainted(arg0, sql, path)
//! ```
//!
//! A conjunction joins atoms with `&&`. In a difference, `len(p)` stands for the path `p`
//! followed by the field `<len>`, which no language can name.

use tx0_summary::{AccessPath, Atom, Field, Root};

/// The field that stands for the length of a path in a difference.
pub(crate) const LEN_FIELD: &str = "<len>";

pub(crate) type Result<T> = std::result::Result<T, String>;

/// Reads an access path.
pub(crate) fn parse_path(text: &str) -> Result<AccessPath> {
    let text = text.trim();
    if let Some(inner) = text.strip_prefix("elem(").and_then(|t| t.strip_suffix(')')) {
        return Ok(parse_path(inner)?.with(Field::Elem));
    }
    let bad = || format!("`{text}` is not an access path");
    let (root, mut rest) = if let Some(name) = text.strip_prefix("global:") {
        // A global's name may contain dots; fields follow a `/`.
        let (name, rest) = name.split_at(name.find(['/', '[']).unwrap_or(name.len()));
        if name.is_empty() {
            return Err(bad());
        }
        (Root::Global(name.into()), rest)
    } else {
        let end = text.find(['.', '[']).unwrap_or(text.len());
        let (head, rest) = text.split_at(end);
        let root = match head {
            "receiver" => Root::Receiver,
            "return" => Root::Return(0),
            _ => {
                if let Some(n) = head.strip_prefix("arg") {
                    Root::Param(n.parse().map_err(|_| bad())?)
                } else if let Some(n) = head.strip_prefix("ret") {
                    Root::Return(n.parse().map_err(|_| bad())?)
                } else {
                    return Err(bad());
                }
            }
        };
        (root, rest)
    };
    let mut path = AccessPath::root(root);
    let mut explicit_star = false;
    while !rest.is_empty() {
        if explicit_star {
            return Err(bad());
        }
        if let Some(r) = rest.strip_prefix("[]") {
            path = path.with(Field::Elem);
            rest = r;
        } else if let Some(r) = rest.strip_prefix(".**") {
            path.star = true;
            explicit_star = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix(".*") {
            path = path.with(Field::Deref);
            rest = r;
        } else if let Some(r) = rest.strip_prefix('.').or_else(|| rest.strip_prefix('/')) {
            let end = r.find(['.', '[']).unwrap_or(r.len());
            let (name, r) = r.split_at(end);
            if name.is_empty()
                || !name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$' || c == '<' || c == '>')
            {
                return Err(bad());
            }
            path = path.with(Field::Name(name.into()));
            rest = r;
        } else {
            return Err(bad());
        }
    }
    Ok(path)
}

/// Writes an access path as [`parse_path`] reads it.
pub(crate) fn path_text(path: &AccessPath) -> String {
    let mut out = match &path.root {
        Root::Receiver => "receiver".to_owned(),
        Root::Param(n) => format!("arg{n}"),
        Root::Return(0) => "return".to_owned(),
        Root::Return(n) => format!("ret{n}"),
        Root::Global(name) => format!("global:{name}"),
    };
    let global = matches!(path.root, Root::Global(_));
    for (i, f) in path.fields.iter().enumerate() {
        match f {
            Field::Name(n) if global && i == 0 => {
                out.push('/');
                out.push_str(n);
            }
            Field::Name(n) => {
                out.push('.');
                out.push_str(n);
            }
            Field::Elem => out.push_str("[]"),
            Field::Deref => out.push_str(".*"),
        }
    }
    if path.star {
        out.push_str(".**");
    }
    out
}

/// A side of a comparison.
enum Term {
    Path(AccessPath),
    Len(AccessPath),
    Int(i64),
    Null,
}

fn parse_term(text: &str) -> Result<Term> {
    let text = text.trim();
    if text == "null" || text == "nil" {
        return Ok(Term::Null);
    }
    if let Ok(n) = text.parse::<i64>() {
        return Ok(Term::Int(n));
    }
    if let Some(inner) = text.strip_prefix("len(").and_then(|t| t.strip_suffix(')')) {
        return Ok(Term::Len(parse_path(inner)?));
    }
    Ok(Term::Path(parse_path(text)?))
}

fn len_path(p: AccessPath) -> AccessPath {
    // Not cut at the depth limit: the field must survive to be read back.
    let mut p = p;
    p.fields.push(Field::Name(LEN_FIELD.into()));
    p
}

fn as_rel(t: Term) -> Option<AccessPath> {
    match t {
        Term::Path(p) => Some(p),
        Term::Len(p) => Some(len_path(p)),
        Term::Int(_) | Term::Null => None,
    }
}

/// Reads one atom.
pub(crate) fn parse_atom(text: &str) -> Result<Atom> {
    let text = text.trim();
    let bad = || format!("`{text}` is not an atom");
    if let Some(inner) = text.strip_prefix("tainted(").and_then(|t| t.strip_suffix(')')) {
        let mut parts = inner.split(',').map(str::trim);
        let path = parse_path(parts.next().ok_or_else(bad)?)?;
        let mut labels: Vec<Box<str>> = parts.map(Into::into).collect();
        if labels.is_empty() || labels.iter().any(|l| l.is_empty()) {
            return Err(bad());
        }
        labels.sort();
        labels.dedup();
        return Ok(Atom::Tainted { path, labels });
    }
    if let Some((lhs, range)) = text.split_once(" in ") {
        let inner = range.trim().strip_prefix('[').and_then(|r| r.strip_suffix(']')).ok_or_else(bad)?;
        let (lo, hi) = inner.split_once(',').ok_or_else(bad)?;
        let lo: i64 = lo.trim().parse().map_err(|_| bad())?;
        let hi: i64 = hi.trim().parse().map_err(|_| bad())?;
        if lo > hi {
            return Err(bad());
        }
        return match parse_term(lhs)? {
            Term::Path(path) => Ok(Atom::Range { path, lo, hi }),
            Term::Len(path) => Ok(Atom::Len { path, lo, hi }),
            _ => Err(bad()),
        };
    }
    let ops = ["==", "!=", "<=", ">=", "<", ">"];
    let (at, op) = ops
        .iter()
        .filter_map(|op| text.find(op).map(|i| (i, *op)))
        .min_by_key(|(i, op)| (*i, std::cmp::Reverse(op.len())))
        .ok_or_else(bad)?;
    let (lhs, rhs) = (&text[..at], &text[at + op.len()..]);
    if let Some(inner) = lhs.trim().strip_prefix("state(").and_then(|t| t.strip_suffix(')')) {
        if op != "==" {
            return Err(bad());
        }
        let state = rhs.trim();
        if state.is_empty() || state.contains(char::is_whitespace) {
            return Err(bad());
        }
        return Ok(Atom::State { path: parse_path(inner)?, state: state.into() });
    }
    // `a - b <= c`
    if let Some((a, b)) = lhs.split_once(" - ") {
        let c: i64 = rhs.trim().parse().map_err(|_| bad())?;
        if op != "<=" {
            return Err(bad());
        }
        let a = as_rel(parse_term(a)?).ok_or_else(bad)?;
        let b = as_rel(parse_term(b)?).ok_or_else(bad)?;
        return Ok(Atom::DiffLe { a, b, c });
    }
    let (l, r) = (parse_term(lhs)?, parse_term(rhs)?);
    let range = |path: AccessPath, len: bool, op: &str, c: i64| -> Result<Atom> {
        let (lo, hi) = match op {
            "==" => (c, c),
            "<=" => (i64::MIN, c),
            "<" => (i64::MIN, c.checked_sub(1).ok_or_else(bad)?),
            ">=" => (c, i64::MAX),
            ">" => (c.checked_add(1).ok_or_else(bad)?, i64::MAX),
            _ => return Err(bad()),
        };
        Ok(if len { Atom::Len { path, lo, hi } } else { Atom::Range { path, lo, hi } })
    };
    match (l, r) {
        (Term::Path(p), Term::Null) | (Term::Null, Term::Path(p)) => match op {
            "==" => Ok(Atom::Null(p)),
            "!=" => Ok(Atom::NonNull(p)),
            _ => Err(bad()),
        },
        (Term::Path(p), Term::Int(c)) => range(p, false, op, c),
        (Term::Len(p), Term::Int(c)) => range(p, true, op, c),
        (Term::Int(c), Term::Path(p)) => range(p, false, flip(op), c),
        (Term::Int(c), Term::Len(p)) => range(p, true, flip(op), c),
        (l, r) => {
            let (a, b) = (as_rel(l).ok_or_else(bad)?, as_rel(r).ok_or_else(bad)?);
            match op {
                "==" => Ok(if a <= b { Atom::Eq(a, b) } else { Atom::Eq(b, a) }),
                "<=" => Ok(Atom::DiffLe { a, b, c: 0 }),
                "<" => Ok(Atom::DiffLe { a, b, c: -1 }),
                ">=" => Ok(Atom::DiffLe { a: b, b: a, c: 0 }),
                ">" => Ok(Atom::DiffLe { a: b, b: a, c: -1 }),
                _ => Err(bad()),
            }
        }
    }
}

fn flip(op: &str) -> &str {
    match op {
        "<" => ">",
        ">" => "<",
        "<=" => ">=",
        ">=" => "<=",
        other => other,
    }
}

fn rel_text(p: &AccessPath) -> String {
    if let Some(Field::Name(n)) = p.fields.last()
        && &**n == LEN_FIELD
        && !p.star
    {
        let mut base = p.clone();
        base.fields.pop();
        return format!("len({})", path_text(&base));
    }
    path_text(p)
}

fn range_text(subject: &str, lo: i64, hi: i64) -> String {
    match (lo, hi) {
        (lo, hi) if lo == hi => format!("{subject} == {lo}"),
        (i64::MIN, hi) => format!("{subject} <= {hi}"),
        (lo, i64::MAX) => format!("{subject} >= {lo}"),
        (lo, hi) => format!("{subject} in [{lo}, {hi}]"),
    }
}

/// Writes an atom as [`parse_atom`] reads it.
pub(crate) fn atom_text(atom: &Atom) -> Result<String> {
    Ok(match atom {
        Atom::Null(p) => format!("{} == null", path_text(p)),
        Atom::NonNull(p) => format!("{} != null", path_text(p)),
        Atom::Range { path, lo, hi } => range_text(&path_text(path), *lo, *hi),
        Atom::Len { path, lo, hi } => range_text(&format!("len({})", path_text(path)), *lo, *hi),
        Atom::DiffLe { a, b, c } => format!("{} - {} <= {c}", rel_text(a), rel_text(b)),
        Atom::Eq(a, b) => format!("{} == {}", rel_text(a), rel_text(b)),
        Atom::State { path, state } => format!("state({}) == {state}", path_text(path)),
        Atom::Tainted { path, labels } => format!("tainted({}, {})", path_text(path), labels.join(", ")),
        Atom::Congruent { .. } | Atom::Bits { .. } => {
            return Err("congruences and known bits have no row syntax".into());
        }
    })
}

/// Reads a conjunction, `a && b && c`.
pub(crate) fn parse_conj(text: &str) -> Result<Vec<Atom>> {
    text.split("&&").map(parse_atom).collect()
}

/// Writes a conjunction.
pub(crate) fn conj_text(atoms: &[Atom]) -> Result<String> {
    Ok(atoms.iter().map(atom_text).collect::<Result<Vec<_>>>()?.join(" && "))
}

/// The atom that holds exactly when `atom` does not, where there is one.
pub(crate) fn negate(atom: &Atom) -> Option<Atom> {
    Some(match atom {
        Atom::Null(p) => Atom::NonNull(p.clone()),
        Atom::NonNull(p) => Atom::Null(p.clone()),
        Atom::Range { path, lo: i64::MIN, hi } if *hi < i64::MAX => {
            Atom::Range { path: path.clone(), lo: hi + 1, hi: i64::MAX }
        }
        Atom::Range { path, lo, hi: i64::MAX } if *lo > i64::MIN => {
            Atom::Range { path: path.clone(), lo: i64::MIN, hi: lo - 1 }
        }
        Atom::Len { path, lo: i64::MIN, hi } if *hi < i64::MAX => {
            Atom::Len { path: path.clone(), lo: hi + 1, hi: i64::MAX }
        }
        Atom::Len { path, lo, hi: i64::MAX } if *lo > i64::MIN => {
            Atom::Len { path: path.clone(), lo: i64::MIN, hi: lo - 1 }
        }
        // a - b <= c  <=>  not (b - a <= -c - 1)
        Atom::DiffLe { a, b, c } => {
            Atom::DiffLe { a: b.clone(), b: a.clone(), c: c.checked_neg()?.checked_sub(1)? }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atoms_read_back_from_their_text() {
        for text in [
            "arg0 == null",
            "receiver.next != null",
            "arg1 >= 0",
            "arg1 <= 9",
            "arg1 in [0, 9]",
            "arg1 == 3",
            "len(arg0) >= 1",
            "len(receiver[]) in [1, 8]",
            "arg0 - len(receiver) <= -1",
            "arg0 - arg1 <= 3",
            "arg0 == return",
            "state(receiver) == Init",
            "tainted(arg0.*, path, sql)",
            "global:os.Args/x[] != null",
            "arg0.a.b.c.d.** != null",
            "ret1 == null",
        ] {
            let atom = parse_atom(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            let again = atom_text(&atom).unwrap();
            assert_eq!(parse_atom(&again).unwrap(), atom, "{text} -> {again}");
            assert_eq!(again, text, "canonical text");
        }
        assert_eq!(
            parse_atom("arg1 < len(receiver)").unwrap(),
            parse_atom("arg1 - len(receiver) <= -1").unwrap()
        );
        assert_eq!(parse_atom("0 < arg0").unwrap(), parse_atom("arg0 >= 1").unwrap());
        assert_eq!(parse_atom("arg0!=null").unwrap(), parse_atom("arg0 != null").unwrap());
        for bad in ["arg0", "x == null", "arg0 < null", "arg0 in [3, 1]", "state(arg0) < S", "tainted(arg0)"]
        {
            assert!(parse_atom(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn negation_is_exact() {
        for text in ["arg0 == null", "arg1 >= 0", "len(arg0) <= 4", "arg0 - arg1 <= 3"] {
            let a = parse_atom(text).unwrap();
            let n = negate(&a).unwrap();
            assert_eq!(negate(&n).unwrap(), a);
        }
        assert!(negate(&parse_atom("arg1 in [0, 9]").unwrap()).is_none());
    }
}
