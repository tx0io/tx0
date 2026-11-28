//! Queries as SMT-LIB 2 text, for recording them and replaying them against other solvers
//! in tests. Nothing on a result path reads or writes this format.
//!
//! Integers are bit vectors (`QF_UFBV`); references are 64-bit vectors with null as zero.
//! Leaves are named after their sort: `v3_i32` is `Var(Int(32), 3)`, `v7_b` a boolean
//! variable, `v2_r` a reference, `f5_i64_r` an application of function 5 returning a 64-bit
//! integer from one reference, `len32_r` the length function of 32 bits on references.
//! Every interior term is a `define-fun` named `t<id>`, so shared subterms are written
//! once. Lengths come with their axiom `0 <= len` (signed), which the solver assumes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::term::{Op, Sort, TermId, Terms};

fn sort_code(sort: Sort) -> String {
    match sort {
        Sort::Bool => "b".to_owned(),
        Sort::Int(w) => format!("i{w}"),
        Sort::Ref => "r".to_owned(),
    }
}

fn sort_text(sort: Sort) -> String {
    match sort {
        Sort::Bool => "Bool".to_owned(),
        Sort::Int(w) => format!("(_ BitVec {w})"),
        Sort::Ref => "(_ BitVec 64)".to_owned(),
    }
}

fn leaf_name(terms: &Terms, t: TermId) -> Option<String> {
    let arg_codes = || {
        terms.args(t).iter().fold(String::new(), |mut s, &a| {
            s.push('_');
            s.push_str(&sort_code(terms.sort(a)));
            s
        })
    };
    match terms.op(t) {
        Op::Var(sort, n) => Some(format!("v{n}_{}", sort_code(sort))),
        Op::App(sort, n) => Some(format!("f{n}_{}{}", sort_code(sort), arg_codes())),
        Op::Len(w) => Some(format!("len{w}{}", arg_codes())),
        _ => None,
    }
}

fn op_name(op: Op) -> &'static str {
    match op {
        Op::Add => "bvadd",
        Op::Sub => "bvsub",
        Op::Mul => "bvmul",
        Op::Neg => "bvneg",
        Op::UDiv => "bvudiv",
        Op::SDiv => "bvsdiv",
        Op::URem => "bvurem",
        Op::SRem => "bvsrem",
        Op::BitAnd => "bvand",
        Op::BitOr => "bvor",
        Op::BitXor => "bvxor",
        Op::BitNot => "bvnot",
        Op::Shl => "bvshl",
        Op::LShr => "bvlshr",
        Op::AShr => "bvashr",
        Op::Eq => "=",
        Op::Ult => "bvult",
        Op::Ule => "bvule",
        Op::Slt => "bvslt",
        Op::Sle => "bvsle",
        Op::Not => "not",
        Op::And => "and",
        Op::Or => "or",
        Op::Const(..) | Op::Var(..) | Op::App(..) | Op::Len(_) | Op::ZExt(_) | Op::SExt(_) | Op::Trunc(_) => {
            ""
        }
    }
}

fn const_text(sort: Sort, v: u64) -> String {
    match sort {
        Sort::Bool => if v == 0 { "false" } else { "true" }.to_owned(),
        Sort::Int(w) => format!("(_ bv{v} {w})"),
        Sort::Ref => format!("(_ bv{v} 64)"),
    }
}

/// Writes `t` as one SMT-LIB expression, subterms inline.
pub(crate) fn write_term(terms: &Terms, t: TermId, out: &mut String) {
    write_with(terms, t, out, &|terms, a, out| write_term(terms, a, out));
}

/// Writes the operation of `t` with its arguments written by `arg`.
fn write_with(terms: &Terms, t: TermId, out: &mut String, arg: &dyn Fn(&Terms, TermId, &mut String)) {
    let op = terms.op(t);
    let args = terms.args(t);
    if let Op::Const(sort, v) = op {
        out.push_str(&const_text(sort, v));
        return;
    }
    let name = leaf_name(terms, t);
    if args.is_empty() {
        out.push_str(&name.unwrap_or_default());
        return;
    }
    out.push('(');
    match op {
        Op::ZExt(w) | Op::SExt(w) => {
            let from = terms.sort(args[0]).width();
            let kind = if matches!(op, Op::ZExt(_)) { "zero_extend" } else { "sign_extend" };
            let _ = write!(out, "(_ {kind} {})", u32::from(w) - from);
        }
        Op::Trunc(w) => {
            let _ = write!(out, "(_ extract {} 0)", u32::from(w) - 1);
        }
        _ => out.push_str(&name.unwrap_or_else(|| op_name(op).to_owned())),
    }
    for &a in args {
        out.push(' ');
        arg(terms, a, out);
    }
    out.push(')');
}

/// The conjunction of `atoms` as a complete SMT-LIB script ending in `(check-sat)`.
#[must_use]
pub fn script(terms: &Terms, atoms: &[TermId]) -> String {
    // Every subterm, in id order, which is an order where arguments come first.
    let mut seen = BTreeSet::new();
    let mut stack: Vec<TermId> = atoms.to_vec();
    while let Some(t) = stack.pop() {
        if seen.insert(t) {
            stack.extend_from_slice(terms.args(t));
        }
    }
    let mut out = String::from("(set-logic QF_UFBV)\n");
    let mut declared = BTreeSet::new();
    for &t in &seen {
        if let Some(name) = leaf_name(terms, t)
            && declared.insert(name.clone())
        {
            let params: Vec<String> = terms.args(t).iter().map(|&a| sort_text(terms.sort(a))).collect();
            let _ = writeln!(out, "(declare-fun {name} ({}) {})", params.join(" "), sort_text(terms.sort(t)));
        }
    }
    let name = |terms: &Terms, a: TermId, out: &mut String| {
        if terms.args(a).is_empty() {
            write_term(terms, a, out);
        } else {
            let _ = write!(out, "t{}", a.as_u32());
        }
    };
    for &t in &seen {
        if terms.args(t).is_empty() {
            continue;
        }
        let _ = write!(out, "(define-fun t{} () {} ", t.as_u32(), sort_text(terms.sort(t)));
        write_with(terms, t, &mut out, &name);
        out.push_str(")\n");
        if let Op::Len(w) = terms.op(t) {
            let _ = writeln!(out, "(assert (bvsle (_ bv0 {w}) t{}))", t.as_u32());
        }
    }
    for &a in atoms {
        out.push_str("(assert ");
        name(terms, a, &mut out);
        out.push_str(")\n");
    }
    out.push_str("(check-sat)\n");
    out
}

#[derive(Debug)]
enum Sexp {
    Atom(String),
    List(Vec<Sexp>),
}

fn tokens(text: &str) -> Result<Vec<Sexp>, String> {
    let mut stack: Vec<Vec<Sexp>> = vec![Vec::new()];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ';' => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '(' => stack.push(Vec::new()),
            ')' => {
                let list = stack.pop().ok_or("unbalanced ')'")?;
                stack.last_mut().ok_or("unbalanced ')'")?.push(Sexp::List(list));
            }
            c if c.is_whitespace() => {}
            c => {
                let mut word = String::from(c);
                while let Some(&d) = chars.peek() {
                    if d.is_whitespace() || d == '(' || d == ')' {
                        break;
                    }
                    word.push(d);
                    chars.next();
                }
                stack.last_mut().ok_or("unbalanced ')'")?.push(Sexp::Atom(word));
            }
        }
    }
    if stack.len() != 1 {
        return Err("unbalanced '('".to_owned());
    }
    Ok(stack.pop().unwrap_or_default())
}

fn parse_sort_code(code: &str) -> Result<Sort, String> {
    match code {
        "b" => Ok(Sort::Bool),
        "r" => Ok(Sort::Ref),
        _ => code
            .strip_prefix('i')
            .and_then(|w| w.parse().ok())
            .map(Sort::Int)
            .ok_or_else(|| format!("unknown sort code `{code}`")),
    }
}

struct Parser<'a> {
    terms: &'a mut Terms,
    defined: BTreeMap<String, TermId>,
}

impl Parser<'_> {
    fn term(&mut self, e: &Sexp) -> Result<TermId, String> {
        match e {
            Sexp::Atom(word) => self.word(word),
            Sexp::List(items) => {
                let (head, rest) = items.split_first().ok_or("empty application")?;
                if let Sexp::Atom(h) = head
                    && h == "_"
                {
                    return self.bv_const(rest);
                }
                let mut args = Vec::with_capacity(rest.len());
                for r in rest {
                    args.push(self.term(r)?);
                }
                match head {
                    Sexp::List(indexed) => self.indexed(indexed, &args),
                    Sexp::Atom(name) => self.apply(name, &args),
                }
            }
        }
    }

    fn word(&mut self, word: &str) -> Result<TermId, String> {
        if let Some(&t) = self.defined.get(word) {
            return Ok(t);
        }
        match word {
            "true" => return Ok(self.terms.tru()),
            "false" => return Ok(self.terms.fals()),
            _ => {}
        }
        if let Some(rest) = word.strip_prefix('v') {
            let (n, code) = rest.split_once('_').ok_or_else(|| format!("bad variable `{word}`"))?;
            let n = n.parse().map_err(|_| format!("bad variable `{word}`"))?;
            let sort = parse_sort_code(code)?;
            return Ok(self.terms.var(sort, n));
        }
        if let Some(bits) = word.strip_prefix("#b") {
            let v = u64::from_str_radix(bits, 2).map_err(|_| format!("bad constant `{word}`"))?;
            let w = u8::try_from(bits.len()).map_err(|_| format!("bad constant `{word}`"))?;
            return Ok(self.terms.konst(Sort::Int(w), v));
        }
        if let Some(hex) = word.strip_prefix("#x") {
            let v = u64::from_str_radix(hex, 16).map_err(|_| format!("bad constant `{word}`"))?;
            let w = u8::try_from(hex.len() * 4).map_err(|_| format!("bad constant `{word}`"))?;
            return Ok(self.terms.konst(Sort::Int(w), v));
        }
        Err(format!("unknown symbol `{word}`"))
    }

    fn bv_const(&mut self, rest: &[Sexp]) -> Result<TermId, String> {
        match rest {
            [Sexp::Atom(v), Sexp::Atom(w)] => {
                let v = v.strip_prefix("bv").and_then(|v| v.parse().ok()).ok_or("bad bit-vector constant")?;
                let w = w.parse().map_err(|_| "bad bit-vector width")?;
                Ok(self.terms.konst(Sort::Int(w), v))
            }
            _ => Err("bad indexed constant".to_owned()),
        }
    }

    fn indexed(&mut self, head: &[Sexp], args: &[TermId]) -> Result<TermId, String> {
        let [arg] = args else { return Err("indexed operations take one argument".to_owned()) };
        let from = self.terms.sort(*arg).width();
        let number = |e: &Sexp| match e {
            Sexp::Atom(n) => n.parse::<u32>().map_err(|_| format!("bad index `{n}`")),
            Sexp::List(_) => Err("bad index".to_owned()),
        };
        let width = |w: u32| u8::try_from(w).map_err(|_| "width over 64".to_owned());
        match head {
            [Sexp::Atom(u), Sexp::Atom(kind), k] if u == "_" && kind == "zero_extend" => {
                Ok(self.terms.mk(Op::ZExt(width(from + number(k)?)?), args))
            }
            [Sexp::Atom(u), Sexp::Atom(kind), k] if u == "_" && kind == "sign_extend" => {
                Ok(self.terms.mk(Op::SExt(width(from + number(k)?)?), args))
            }
            [Sexp::Atom(u), Sexp::Atom(kind), hi, lo]
                if u == "_" && kind == "extract" && number(lo)? == 0 =>
            {
                Ok(self.terms.mk(Op::Trunc(width(number(hi)? + 1)?), args))
            }
            _ => Err("unsupported indexed operation".to_owned()),
        }
    }

    fn apply(&mut self, name: &str, args: &[TermId]) -> Result<TermId, String> {
        let op = match name {
            "bvadd" => Op::Add,
            "bvsub" => Op::Sub,
            "bvmul" => Op::Mul,
            "bvneg" => Op::Neg,
            "bvudiv" => Op::UDiv,
            "bvsdiv" => Op::SDiv,
            "bvurem" => Op::URem,
            "bvsrem" => Op::SRem,
            "bvand" => Op::BitAnd,
            "bvor" => Op::BitOr,
            "bvxor" => Op::BitXor,
            "bvnot" => Op::BitNot,
            "bvshl" => Op::Shl,
            "bvlshr" => Op::LShr,
            "bvashr" => Op::AShr,
            "=" => Op::Eq,
            "bvult" => Op::Ult,
            "bvule" => Op::Ule,
            "bvslt" => Op::Slt,
            "bvsle" => Op::Sle,
            "not" => Op::Not,
            "and" | "or" => {
                let op = if name == "and" { Op::And } else { Op::Or };
                let (&first, rest) = args.split_first().ok_or("empty and/or")?;
                return Ok(rest.iter().fold(first, |acc, &a| self.terms.mk(op, &[acc, a])));
            }
            _ => {
                if let Some(rest) = name.strip_prefix("len") {
                    let w = rest.split('_').next().and_then(|w| w.parse().ok()).ok_or("bad length")?;
                    return Ok(self.terms.mk(Op::Len(w), args));
                }
                if let Some(rest) = name.strip_prefix('f') {
                    let mut parts = rest.split('_');
                    let n = parts.next().and_then(|n| n.parse().ok()).ok_or("bad function")?;
                    let sort = parse_sort_code(parts.next().ok_or("bad function")?)?;
                    return Ok(self.terms.app(sort, n, args));
                }
                return Err(format!("unsupported operation `{name}`"));
            }
        };
        if op == Op::Eq
            && let [a, b] = *args
        {
            // References are written as 64-bit vectors; a constant compared with one is null.
            let fix = |p: &mut Self, x: TermId, other: TermId| match (p.terms.sort(other), p.terms.op(x)) {
                (Sort::Ref, Op::Const(Sort::Int(64), v)) => p.terms.konst(Sort::Ref, v),
                _ => x,
            };
            let (a, b) = (fix(self, a, b), fix(self, b, a));
            return Ok(self.terms.mk(op, &[a, b]));
        }
        Ok(self.terms.mk(op, args))
    }
}

/// The asserted terms of a script in the subset [`script`] writes, built in `terms`.
///
/// # Errors
///
/// When the text is not in that subset.
pub fn parse(text: &str, terms: &mut Terms) -> Result<Vec<TermId>, String> {
    let mut parser = Parser { terms, defined: BTreeMap::new() };
    let mut atoms = Vec::new();
    for command in tokens(text)? {
        let Sexp::List(items) = command else { return Err("a command is a list".to_owned()) };
        match items.as_slice() {
            [Sexp::Atom(c), Sexp::Atom(name), Sexp::List(params), _sort, body]
                if c == "define-fun" && params.is_empty() =>
            {
                let t = parser.term(body)?;
                parser.defined.insert(name.clone(), t);
            }
            [Sexp::Atom(c), body] if c == "assert" => atoms.push(parser.term(body)?),
            [Sexp::Atom(c), ..]
                if matches!(
                    c.as_str(),
                    "set-logic" | "declare-fun" | "check-sat" | "exit" | "set-info" | "set-option"
                ) => {}
            _ => return Err("unsupported command".to_owned()),
        }
    }
    Ok(atoms)
}
