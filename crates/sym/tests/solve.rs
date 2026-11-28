//! The solver: one test per theory, random conjunctions against brute force over small
//! widths, incremental use against fresh solvers, and a replay against Z3 when a local
//! binary exists.

#![allow(clippy::many_single_char_names, clippy::similar_names)]

use std::fmt::Write as _;

use tx0_sym::solve::{Budget, Check, Solver, smtlib};
use tx0_sym::{Op, Sort, TermId, Terms};
use tx0_testkit::{Gen, check, for_each_seed};

const BIG: Budget = Budget { steps: 100_000 };

fn solve(terms: &Terms, atoms: &[TermId]) -> Check {
    let mut s = Solver::new();
    for &a in atoms {
        s.push(a);
    }
    s.check(terms, BIG)
}

fn assert_unsat(terms: &Terms, atoms: &[TermId]) {
    let answer = solve(terms, atoms);
    let shown: Vec<String> = atoms.iter().map(|&a| terms.display(a)).collect();
    assert_eq!(answer, Check::Unsat, "{shown:?}");
}

fn assert_sat(terms: &Terms, atoms: &[TermId]) {
    let answer = solve(terms, atoms);
    let shown: Vec<String> = atoms.iter().map(|&a| terms.display(a)).collect();
    let Check::Sat(Some(model)) = answer else { panic!("expected a model for {shown:?}, got {answer:?}") };
    for &a in atoms {
        let v = terms.eval(a, &mut |leaf| model.value(leaf).expect("leaves are valued"));
        assert_eq!(v, 1, "{} under {model:?}", terms.display(a));
    }
}

#[test]
fn equality_and_congruence() {
    let mut t = Terms::new();
    let s = Sort::Int(32);
    let [x, y, z] = [t.var(s, 0), t.var(s, 1), t.var(s, 2)];
    let fx = t.app(s, 0, &[x]);
    let fy = t.app(s, 0, &[y]);
    let a = t.eq(x, y);
    let b = t.ne(fx, fy);
    assert_unsat(&t, &[a, b]);
    let c = t.eq(y, z);
    let d = t.ne(x, z);
    assert_unsat(&t, &[a, c, d]);
    assert_sat(&t, &[a, d]);
    // f(f(x)) = x and f(f(f(x))) = x imply f(x) = x.
    let ffx = t.app(s, 0, &[fx]);
    let fffx = t.app(s, 0, &[ffx]);
    let e1 = t.eq(ffx, x);
    let e2 = t.eq(fffx, x);
    let e3 = t.ne(fx, x);
    assert_unsat(&t, &[e1, e2, e3]);
    assert_sat(&t, &[e1, e3]);
}

#[test]
fn null_references() {
    let mut t = Terms::new();
    let p = t.var(Sort::Ref, 0);
    let q = t.var(Sort::Ref, 1);
    let null = t.null();
    let is_null = t.eq(p, null);
    let not_null = t.ne(p, null);
    assert_unsat(&t, &[is_null, not_null]);
    assert_sat(&t, &[not_null]);
    let same = t.eq(p, q);
    let q_null = t.eq(q, null);
    assert_unsat(&t, &[same, q_null, not_null]);
    // Lengths of equal references are equal.
    let lp = t.len_of(64, p);
    let lq = t.len_of(64, q);
    let zero = t.int(64, 0);
    let empty = t.eq(lq, zero);
    let nonempty = t.ne(lp, zero);
    assert_unsat(&t, &[same, empty, nonempty]);
    // Lengths are not negative.
    let neg = t.slt(lp, zero);
    assert_unsat(&t, &[neg]);
}

#[test]
fn intervals_and_disequalities() {
    let mut t = Terms::new();
    let s = Sort::Int(32);
    let x = t.var(s, 0);
    let five = t.int(32, 5);
    let ten = t.int(32, 10);
    let a = t.slt(x, five);
    let b = t.slt(ten, x);
    assert_unsat(&t, &[a, b]);
    assert_sat(&t, &[a]);
    let three = t.int(32, 3);
    let below = t.ult(x, three);
    let mut atoms = vec![below];
    for k in 0..3 {
        let c = t.int(32, k);
        atoms.push(t.ne(x, c));
    }
    assert_unsat(&t, &atoms);
    atoms.pop();
    assert_sat(&t, &atoms);
}

#[test]
fn wraparound() {
    let mut t = Terms::new();
    let s = Sort::Int(8);
    let x = t.var(s, 0);
    let one = t.int(8, 1);
    let x1 = t.add(x, one);
    // x + 1 == 0 only for x == 255.
    let zero = t.int(8, 0);
    let wraps = t.eq(x1, zero);
    let max = t.int(8, -1);
    let below_max = t.ult(x, max);
    assert_unsat(&t, &[wraps, below_max]);
    assert_sat(&t, &[wraps]);
    // x + 1 <= x (signed) only when x is the maximum.
    let smax = t.int(8, 127);
    let small = t.slt(x, smax);
    let no_growth = t.sle(x1, x);
    assert_unsat(&t, &[small, no_growth]);
    assert_sat(&t, &[no_growth]);
    // A product that cannot wrap stays in range.
    let s16 = Sort::Int(16);
    let n = t.var(s16, 1);
    let lim = t.int(16, 100);
    let n_small = t.ult(n, lim);
    let k = t.int(16, 16);
    let size = t.mul(n, k);
    let big = t.int(16, 1600);
    let too_big = t.ule(big, size);
    assert_unsat(&t, &[n_small, too_big]);
}

#[test]
fn congruences_and_known_bits() {
    let mut t = Terms::new();
    let s = Sort::Int(32);
    let [x, y] = [t.var(s, 0), t.var(s, 1)];
    let four = t.int(32, 4);
    let two = t.int(32, 2);
    let one = t.int(32, 1);
    let x4 = t.mul(x, four);
    let odd = t.add(x4, one);
    let even = t.mul(y, two);
    let e = t.eq(odd, even);
    assert_unsat(&t, &[e]);
    let three = t.int(32, 3);
    let low1 = t.mk(Op::BitAnd, &[x, one]);
    let low2 = t.mk(Op::BitAnd, &[x, three]);
    let a = t.eq(low1, one);
    let b = t.eq(low2, two);
    assert_unsat(&t, &[a, b]);
    let c = t.eq(low2, three);
    assert_sat(&t, &[a, c]);
    // A multiple of 4 between 1 and 3 does not exist.
    let lo = t.ule(one, x4);
    let hi = t.ule(x4, three);
    assert_unsat(&t, &[lo, hi]);
}

#[test]
fn difference_constraints() {
    let mut t = Terms::new();
    let s = Sort::Int(64);
    let [i, n, j] = [t.var(s, 0), t.var(s, 1), t.var(s, 2)];
    let a = t.slt(i, n);
    let b = t.slt(n, j);
    let c = t.slt(j, i);
    assert_unsat(&t, &[a, b, c]);
    assert_sat(&t, &[a, b]);
    // i < len(xs) and i + 1 > len(xs) with i + 1 not wrapping: i + 1 == len(xs) is the only
    // case, so i + 1 < len(xs) together with that is impossible.
    let r = t.var(Sort::Ref, 0);
    let len = t.len_of(64, r);
    let one = t.int(64, 1);
    let i1 = t.add(i, one);
    let zero = t.int(64, 0);
    let nonneg = t.sle(zero, i);
    let in_bounds = t.slt(i, len);
    let past = t.sle(len, i);
    assert_unsat(&t, &[nonneg, in_bounds, past]);
    let next_in = t.slt(i1, len);
    let next_out = t.sle(len, i1);
    assert_unsat(&t, &[nonneg, in_bounds, next_in, next_out]);
    assert_sat(&t, &[nonneg, in_bounds, next_out]);
    // Equalities join the graph: i < j, j == k, k < i.
    let k = t.var(s, 3);
    let lt = t.slt(i, j);
    let eq = t.eq(j, k);
    let back = t.slt(k, i);
    assert_unsat(&t, &[lt, eq, back]);
}

#[test]
fn division_by_a_difference() {
    // avg = total / (count - skipped), with skipped <= count and count == skipped possible.
    let mut t = Terms::new();
    let s = Sort::Int(32);
    let [count, skipped] = [t.var(s, 0), t.var(s, 1)];
    let le = t.sle(skipped, count);
    let d = t.sub(count, skipped);
    let zero = t.int(32, 0);
    let is_zero = t.eq(d, zero);
    assert_sat(&t, &[le, is_zero]);
    let guard = t.ne(count, skipped);
    assert_unsat(&t, &[le, guard, is_zero]);
}

#[test]
fn booleans_split_on_disjunctions() {
    let mut t = Terms::new();
    let s = Sort::Int(32);
    let x = t.var(s, 0);
    let one = t.int(32, 1);
    let two = t.int(32, 2);
    let a = t.eq(x, one);
    let b = t.eq(x, two);
    let either = t.or(a, b);
    let ten = t.int(32, 10);
    let big = t.slt(ten, x);
    assert_unsat(&t, &[either, big]);
    assert_sat(&t, &[either]);
    let p = t.var(Sort::Bool, 0);
    let q = t.var(Sort::Bool, 1);
    let pq = t.and(p, q);
    let npq = t.not(pq);
    assert_unsat(&t, &[npq, p, q]);
    assert_sat(&t, &[npq, p]);
}

#[test]
fn push_and_pop_restore_the_state() {
    let mut t = Terms::new();
    let s = Sort::Int(32);
    let [x, y] = [t.var(s, 0), t.var(s, 1)];
    let a = t.slt(x, y);
    let b = t.slt(y, x);
    let c = t.eq(x, y);
    let mut solver = Solver::new();
    solver.push(a);
    assert!(matches!(solver.check(&t, BIG), Check::Sat(Some(_))));
    solver.push(b);
    assert_eq!(solver.check(&t, BIG), Check::Unsat);
    solver.pop();
    assert!(matches!(solver.check(&t, BIG), Check::Sat(Some(_))));
    assert_eq!(solver.check_with(&t, c, BIG), Check::Unsat);
    assert!(matches!(solver.check(&t, BIG), Check::Sat(Some(_))));
    solver.pop();
    solver.push(c);
    assert!(matches!(solver.check(&t, BIG), Check::Sat(Some(_))));
    assert_eq!(solver.depth(), 1);
    solver.clear();
    assert_eq!(solver.depth(), 0);
}

#[test]
fn a_small_budget_answers_unknown_and_the_next_check_continues() {
    let mut t = Terms::new();
    let s = Sort::Int(64);
    let vars: Vec<TermId> = (0..40).map(|i| t.var(s, i)).collect();
    let mut solver = Solver::new();
    for w in vars.windows(2) {
        let lt = t.slt(w[0], w[1]);
        solver.push(lt);
    }
    let back = t.slt(vars[39], vars[0]);
    solver.push(back);
    assert_eq!(solver.check(&t, Budget::new(10)), Check::Unknown);
    let mut answer = Check::Unknown;
    for _ in 0..1_000 {
        answer = solver.check(&t, Budget::new(50));
        if answer != Check::Unknown {
            break;
        }
    }
    assert_eq!(answer, Check::Unsat);
}

// Random conjunctions against brute force.

const VARS: u32 = 3;

fn int_term(g: &mut Gen, t: &mut Terms, w: u8, depth: u32) -> TermId {
    let s = Sort::Int(w);
    if depth == 0 || g.ratio(1, 3) {
        return if g.ratio(2, 3) {
            t.var(s, u32::try_from(g.below(u64::from(VARS))).unwrap_or(0))
        } else {
            t.konst(s, g.below(1 << w))
        };
    }
    let op = *g.pick(&[
        Op::Add,
        Op::Sub,
        Op::Mul,
        Op::Neg,
        Op::BitAnd,
        Op::BitOr,
        Op::BitXor,
        Op::BitNot,
        Op::Shl,
        Op::LShr,
        Op::AShr,
        Op::UDiv,
        Op::URem,
        Op::SRem,
        Op::SDiv,
    ]);
    let a = int_term(g, t, w, depth - 1);
    if matches!(op, Op::Neg | Op::BitNot) {
        return t.mk(op, &[a]);
    }
    let b = int_term(g, t, w, depth - 1);
    t.mk(op, &[a, b])
}

fn atom(g: &mut Gen, t: &mut Terms, w: u8, depth: u32) -> TermId {
    if depth > 0 && g.ratio(1, 4) {
        let a = atom(g, t, w, depth - 1);
        let b = atom(g, t, w, depth - 1);
        return match g.below(3) {
            0 => t.or(a, b),
            1 => t.and(a, b),
            _ => t.not(a),
        };
    }
    let op = *g.pick(&[Op::Eq, Op::Ult, Op::Ule, Op::Slt, Op::Sle]);
    let a = int_term(g, t, w, 2);
    let b = int_term(g, t, w, 1);
    let c = t.mk(op, &[a, b]);
    if g.ratio(1, 3) { t.not(c) } else { c }
}

fn holds(t: &Terms, atoms: &[TermId], env: &[u64]) -> bool {
    atoms.iter().all(|&a| {
        t.eval(a, &mut |leaf| match t.op(leaf) {
            Op::Var(_, n) => env[n as usize],
            _ => unreachable!("only variables are leaves"),
        }) == 1
    })
}

fn brute_sat(t: &Terms, atoms: &[TermId], w: u8) -> bool {
    let n = 1u64 << w;
    let mut env = [0u64; VARS as usize];
    for code in 0..n.pow(VARS) {
        let mut c = code;
        for v in &mut env {
            *v = c % n;
            c /= n;
        }
        if holds(t, atoms, &env) {
            return true;
        }
    }
    false
}

#[derive(Default, Debug)]
struct Tally {
    sat: u64,
    unsat: u64,
    unknown_sat: u64,
    unknown_unsat: u64,
}

fn compare(t: &Terms, atoms: &[TermId], w: u8, answer: &Check, tally: &mut Tally) {
    let truth = brute_sat(t, atoms, w);
    let shown = || atoms.iter().map(|&a| t.display(a)).collect::<Vec<_>>().join(" && ");
    match answer {
        Check::Unsat => {
            assert!(!truth, "unsound Unsat at width {w}: {}", shown());
            tally.unsat += 1;
        }
        Check::Sat(model) => {
            assert!(truth, "Sat without a solution at width {w}: {}", shown());
            if let Some(model) = model {
                for &a in atoms {
                    let v = t.eval(a, &mut |leaf| model.value(leaf).unwrap_or(0));
                    assert_eq!(v, 1, "model does not satisfy {}: {model:?}", t.display(a));
                }
            }
            tally.sat += 1;
        }
        Check::Unknown => {
            if truth {
                tally.unknown_sat += 1;
            } else {
                tally.unknown_unsat += 1;
            }
        }
    }
}

#[test]
fn random_conjunctions_agree_with_brute_force() {
    let mut tally = Tally::default();
    check("solver answers agree with brute force", tx0_testkit::cases(3_000), |g| {
        let w = u8::try_from(g.int_in(1..=4u64)).unwrap_or(1);
        let mut t = Terms::new();
        let atoms: Vec<TermId> = (0..g.int_in(1..=4u64)).map(|_| atom(g, &mut t, w, 1)).collect();
        let answer = solve(&t, &atoms);
        compare(&t, &atoms, w, &answer, &mut tally);
    });
    eprintln!("random conjunctions: {tally:?}");
}

#[test]
fn incremental_answers_agree_with_brute_force() {
    let mut tally = Tally::default();
    for_each_seed(400, |seed| {
        let mut g = Gen::from_seed(seed);
        let w = u8::try_from(g.int_in(2..=4u64)).unwrap_or(2);
        let mut t = Terms::new();
        let pool: Vec<TermId> = (0..8).map(|_| atom(&mut g, &mut t, w, 1)).collect();
        let mut solver = Solver::new();
        for _ in 0..12 {
            if solver.depth() > 0 && g.ratio(1, 3) {
                solver.pop();
            } else {
                solver.push(*g.pick(&pool));
            }
            let budget = if g.ratio(1, 4) { Budget::new(30) } else { BIG };
            let answer = solver.check(&t, budget);
            let atoms = solver.atoms().to_vec();
            compare(&t, &atoms, w, &answer, &mut tally);
        }
    });
    eprintln!("incremental: {tally:?}");
}

#[test]
fn queries_round_trip_through_smtlib() {
    for_each_seed(200, |seed| {
        let mut g = Gen::from_seed(seed);
        let w = u8::try_from(g.int_in(1..=8u64)).unwrap_or(1);
        let mut t = Terms::new();
        let atoms: Vec<TermId> = (0..3).map(|_| atom(&mut g, &mut t, w, 2)).collect();
        let text = smtlib::script(&t, &atoms);
        let parsed = smtlib::parse(&text, &mut t).expect("our own scripts parse");
        assert_eq!(parsed, atoms, "{text}");
    });
}

/// Replays random queries, and SMT-LIB files from `TX0_SYM_SMT_DIR` if set, against a
/// local `z3`: any query we call Unsat that Z3 calls sat is a soundness bug.
#[test]
#[ignore = "needs a local z3 binary"]
fn replay_against_z3() {
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    let z3 = |script: &str| -> Option<String> {
        let mut child = Command::new("z3")
            .args(["-in", "-T:10"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        child.stdin.take()?.write_all(script.as_bytes()).ok()?;
        let out = child.wait_with_output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    if z3("(check-sat)").is_none() {
        eprintln!("no z3 binary; skipped");
        return;
    }
    let mut scripts: Vec<String> = Vec::new();
    if let Ok(dir) = std::env::var("TX0_SYM_SMT_DIR") {
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .expect("readable directory")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        paths.sort();
        for p in paths {
            scripts.push(std::fs::read_to_string(p).expect("readable script"));
        }
    }
    for seed in 0..tx0_testkit::cases(500) {
        let mut g = Gen::from_seed(seed);
        let w = *g.pick(&[8u8, 16, 32, 64]);
        let mut t = Terms::new();
        let atoms: Vec<TermId> = (0..g.int_in(1..=5u64)).map(|_| atom(&mut g, &mut t, w, 2)).collect();
        scripts.push(smtlib::script(&t, &atoms));
    }
    let (mut agree_unsat, mut agree_sat, mut we_unknown, mut z3_proves_more) = (0, 0, 0, 0);
    let mut report = String::new();
    for script in &scripts {
        let mut t = Terms::new();
        let atoms = smtlib::parse(script, &mut t).expect("parsable script");
        let ours = solve(&t, &atoms);
        let theirs = z3(script).unwrap_or_default();
        match (&ours, theirs.as_str()) {
            (Check::Unsat, "sat") => panic!("unsound Unsat; Z3 says sat:\n{script}"),
            (Check::Sat(_), "unsat") => panic!("Sat with a checked model; Z3 says unsat:\n{script}"),
            (Check::Unsat, _) => agree_unsat += 1,
            (Check::Sat(_), _) => agree_sat += 1,
            (Check::Unknown, "unsat") => {
                z3_proves_more += 1;
                let _ = writeln!(report, "{script}");
            }
            (Check::Unknown, _) => we_unknown += 1,
        }
    }
    eprintln!(
        "z3 replay: {} queries, both unsat {agree_unsat}, both sat {agree_sat}, unknown where z3 says sat {we_unknown}, unknown where z3 proves unsat {z3_proves_more}",
        scripts.len()
    );
}
