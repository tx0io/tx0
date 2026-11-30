//! The analyses on random programs: their facts hold in every run of the program, and the
//! solver's results do not depend on the order it takes blocks in.

use tx0_dataflow::{
    Analysis, BitSet, Direction, Lattice, Limits, Liveness, constants, needed_values, nullness, solve,
    solve_in_order, summarize,
};
use tx0_ir::{
    BlockId, Body, BodyKind, Builder, Constant, Dominators, Edge, FuncKey, Inst, OpKind, Place, Span,
    Terminator, Var,
};
use tx0_summary::{Nullness, Summary};
use tx0_testkit::{Gen, check};

#[derive(Clone, Debug)]
enum Stmt {
    Null(usize),
    Object(usize),
    Int(usize, i64),
    Add(usize, usize, i64),
    Copy(usize, usize),
    /// Reads a field, which fails on null.
    Deref(usize),
}

#[derive(Clone, Debug)]
enum Exit {
    Goto(usize),
    /// On the next input bit.
    Branch(usize, usize),
    /// To the first block if the variable is null.
    IfNull(usize, usize, usize),
    Return(usize),
}

#[derive(Clone, Debug)]
struct Program {
    vars: usize,
    blocks: Vec<(Vec<Stmt>, Exit)>,
}

fn program(g: &mut Gen) -> Program {
    let vars = g.int_in(1..=3usize);
    let count = g.int_in(1..=7usize);
    let target = |g: &mut Gen| if count == 1 { 0 } else { g.int_in(1..=count - 1) };
    let blocks = (0..count)
        .map(|i| {
            // Every variable starts with a value, as in languages that check definite
            // assignment or give zero values.
            let mut stmts: Vec<Stmt> =
                if i == 0 { (0..vars).map(|x| Stmt::Int(x, 0)).collect() } else { vec![] };
            stmts.extend(g.vec(0..=4, |g| match g.below(6) {
                0 => Stmt::Null(g.index(vars)),
                1 => Stmt::Object(g.index(vars)),
                2 => Stmt::Int(g.index(vars), g.int_in(-2..=2)),
                3 => Stmt::Add(g.index(vars), g.index(vars), g.int_in(-2..=2)),
                4 => Stmt::Copy(g.index(vars), g.index(vars)),
                _ => Stmt::Deref(g.index(vars)),
            }));
            let exit = match g.below(if count == 1 { 1 } else { 4 }) {
                0 => Exit::Return(g.index(vars)),
                1 => Exit::Goto(target(g)),
                2 => Exit::Branch(target(g), target(g)),
                _ => Exit::IfNull(g.index(vars), target(g), target(g)),
            };
            (stmts, exit)
        })
        .collect();
    Program { vars, blocks }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum V {
    Undef,
    Null,
    Object,
    Int(i64),
    Other,
}

#[derive(Debug, Default)]
struct Run {
    returned: Option<V>,
    /// For each dereference site that ran, whether the value was null.
    derefs: Vec<(u32, bool)>,
}

const STEPS: usize = 100;

fn run(program: &Program, inputs: &[bool]) -> Run {
    let mut vars = vec![V::Undef; program.vars];
    let mut inputs = inputs.iter();
    let mut out = Run::default();
    let mut block = 0;
    for _ in 0..STEPS {
        let (stmts, exit) = &program.blocks[block];
        for (i, stmt) in stmts.iter().enumerate() {
            match *stmt {
                Stmt::Null(x) => vars[x] = V::Null,
                Stmt::Object(x) => vars[x] = V::Object,
                Stmt::Int(x, c) => vars[x] = V::Int(c),
                Stmt::Add(x, y, c) => {
                    vars[x] = match vars[y] {
                        V::Int(a) => V::Int(a + c),
                        V::Undef => V::Undef,
                        _ => V::Other,
                    }
                }
                Stmt::Copy(x, y) => vars[x] = vars[y],
                Stmt::Deref(x) => {
                    out.derefs.push((site(block, i), vars[x] == V::Null));
                    // An undefined value may be null as well; the run stops either way.
                    if matches!(vars[x], V::Null | V::Undef) {
                        return out;
                    }
                }
            }
        }
        block = match *exit {
            Exit::Goto(b) => b,
            Exit::Branch(t, e) => {
                if *inputs.next().unwrap_or(&false) {
                    t
                } else {
                    e
                }
            }
            Exit::IfNull(x, t, e) => {
                if vars[x] == V::Null {
                    t
                } else {
                    e
                }
            }
            Exit::Return(x) => {
                out.returned = Some(vars[x]);
                return out;
            }
        };
    }
    out
}

fn site(block: usize, stmt: usize) -> u32 {
    u32::try_from(block * 100 + stmt + 1).unwrap()
}

fn build(program: &Program) -> Body {
    let mut b = Builder::new(FuncKey::default(), BodyKind::Function, Span::default());
    let vars: Vec<Var> = (0..program.vars).map(|i| b.new_var(&format!("x{i}"))).collect();
    let mut blocks = vec![b.entry()];
    blocks.extend((1..program.blocks.len()).map(|_| b.new_block(Span::default())));
    let input = b.intern("input");
    let field = b.intern("f");
    let none = Span::default();
    for (i, (stmts, exit)) in program.blocks.iter().enumerate() {
        let at = blocks[i];
        for (j, stmt) in stmts.iter().enumerate() {
            match *stmt {
                Stmt::Null(x) => {
                    let v = b.constant(at, Constant::Null, none);
                    b.write_var(vars[x], at, v);
                }
                Stmt::Object(x) => {
                    let v = b.alloc(at, None, none);
                    b.write_var(vars[x], at, v);
                }
                Stmt::Int(x, c) => {
                    let v = b.constant(at, Constant::Int(c), none);
                    b.write_var(vars[x], at, v);
                }
                Stmt::Add(target, source, amount) => {
                    let operand = b.read_var(vars[source], at);
                    let amount = b.constant(at, Constant::Int(amount), none);
                    let sum = b.op(at, OpKind::Add, vec![operand, amount], none);
                    b.write_var(vars[target], at, sum);
                }
                Stmt::Copy(x, y) => {
                    let v = b.read_var(vars[y], at);
                    b.write_var(vars[x], at, v);
                }
                Stmt::Deref(x) => {
                    let base = b.read_var(vars[x], at);
                    let s = site(i, j);
                    b.load(at, Place::Field { base, field }, Span::new(s, s));
                }
            }
        }
        let term = match *exit {
            Exit::Goto(t) => Terminator::Goto(Edge::to(blocks[t])),
            Exit::Branch(t, e) => {
                let cond =
                    b.define(at, none, |dst| Inst::Intrinsic { dst: Some(dst), name: input, args: vec![] });
                Terminator::Branch { cond, then: Edge::to(blocks[t]), else_: Edge::to(blocks[e]) }
            }
            Exit::IfNull(x, t, e) => {
                let value = b.read_var(vars[x], at);
                let null = b.constant(at, Constant::Null, none);
                let cond = b.op(at, OpKind::Eq, vec![value, null], none);
                Terminator::Branch { cond, then: Edge::to(blocks[t]), else_: Edge::to(blocks[e]) }
            }
            Exit::Return(x) => Terminator::Return(vec![b.read_var(vars[x], at)]),
        };
        b.terminate(at, term, Span::default());
    }
    b.finish().unwrap()
}

fn inputs(g: &mut Gen) -> Vec<bool> {
    g.vec(0..=12, Gen::bool)
}

#[test]
fn summaries_hold_in_every_run() {
    check("summaries_hold_in_every_run", 1000, |g| {
        let program = g.draw(program);
        let body = build(&program);
        let constants = constants(&body, 100_000);
        let nulls = nullness(&body, Limits::default());
        let summary = summarize(&body, &constants, &nulls);
        assert_eq!(Summary::decode(&summary.encode()).as_ref(), Ok(&summary));
        assert_eq!(summary.clone().canonical(), summary, "summaries are canonical");
        let fact = summary.specs.first().and_then(|spec| spec.post.ret.iter().find(|f| f.index == 0));
        for _ in 0..8 {
            let inputs = g.draw(inputs);
            let Some(returned) = run(&program, &inputs).returned else { continue };
            let context = format!("returned {returned:?}, summary {summary:?}\n{}", body.dump());
            assert!(
                !summary.specs.is_empty(),
                "a returning program is summarized as never returning: {context}"
            );
            let Some(fact) = fact else { continue };
            if let Some((lo, hi)) = fact.range {
                assert!(matches!(returned, V::Int(c) if lo <= c && c <= hi), "{context}");
            }
            match fact.null {
                Nullness::Null => assert_eq!(returned, V::Null, "{context}"),
                Nullness::NonNull => {
                    assert!(matches!(returned, V::Object | V::Int(_) | V::Other), "{context}");
                }
                Nullness::MaybeNull | Nullness::Unknown => {}
            }
        }
    });
}

#[test]
fn dereferences_of_null_on_every_path_are_null_in_every_run() {
    check("dereferences_of_null_on_every_path_are_null_in_every_run", 1000, |g| {
        let program = g.draw(program);
        let body = build(&program);
        let nulls = nullness(&body, Limits::default());
        let site_of = |block: BlockId, inst: usize| match &body.insts_of(block)[inst] {
            Inst::Load { dst, .. } => body.value(*dst).span.start,
            _ => unreachable!("dereferences are loads"),
        };
        let listed: Vec<(u32, bool)> =
            nulls.derefs.iter().map(|d| (site_of(d.block, d.inst), d.always)).collect();
        for _ in 0..8 {
            let inputs = g.draw(inputs);
            for (site, null) in run(&program, &inputs).derefs {
                let entry = listed.iter().find(|(s, _)| *s == site);
                if entry.is_some_and(|(_, always)| *always) {
                    assert!(null, "site {site} is listed as null on every path\n{}", body.dump());
                }
            }
        }
    });
}

/// The blocks that run before a block on every path to it: dominators as a forward
/// dataflow problem.
struct Before;

#[derive(Clone, PartialEq, Debug)]
struct All(BitSet, bool);

impl Lattice for All {
    fn join(&mut self, other: &Self) -> bool {
        // Intersection, with `true` standing for the set of all blocks.
        let joined = match (self.1, other.1) {
            (true, _) => other.clone(),
            (_, true) => return false,
            _ => {
                let mut out = self.0.clone();
                for i in self.0.iter() {
                    if !other.0.contains(i) {
                        out.remove(i);
                    }
                }
                All(out, false)
            }
        };
        let changed = joined != *self;
        *self = joined;
        changed
    }
}

impl Analysis for Before {
    type State = All;
    const DIRECTION: Direction = Direction::Forward;

    fn bottom(&self, body: &Body) -> All {
        All(BitSet::new(body.blocks.len()), true)
    }

    fn boundary(&self, body: &Body) -> All {
        All(BitSet::new(body.blocks.len()), false)
    }

    fn transfer_block(&self, _: &Body, block: BlockId, state: &mut All) {
        state.0.insert(block.index());
    }
}

/// [`Before`] that keeps the facts at the end of even blocks only.
struct BeforeEven;

impl Analysis for BeforeEven {
    type State = All;
    const DIRECTION: Direction = Direction::Forward;

    fn bottom(&self, body: &Body) -> All {
        Before.bottom(body)
    }

    fn boundary(&self, body: &Body) -> All {
        Before.boundary(body)
    }

    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut All) {
        Before.transfer_block(body, block, state);
    }

    fn keeps_end(&self, _: &Body, block: BlockId) -> bool {
        block.index().is_multiple_of(2)
    }
}

/// Facts at the ends a forward analysis does not keep are never read by the solver: the
/// starts and the ends it keeps are those of keeping all.
#[test]
fn ends_left_out_change_no_other_result() {
    check("ends_left_out_change_no_other_result", 500, |g| {
        let body = build(&g.draw(program));
        let limits = Limits { steps: u64::MAX, widen_after: u32::MAX };
        let all = solve(&Before, &body, limits);
        let some = solve(&BeforeEven, &body, limits);
        assert_eq!(all.start, some.start);
        for b in body.block_ids() {
            let expected =
                if b.index().is_multiple_of(2) { all.end[b.index()].clone() } else { Before.bottom(&body) };
            assert_eq!(some.end[b.index()], expected, "{b}");
        }
    });
}

fn shuffled(g: &mut Gen, n: usize) -> Vec<u32> {
    let mut order: Vec<u32> = (0..u32::try_from(n).unwrap()).collect();
    for i in (1..n).rev() {
        order.swap(i, g.index(i + 1));
    }
    order
}

#[test]
fn forward_results_do_not_depend_on_the_order_and_give_the_dominators() {
    check("forward_results_do_not_depend_on_the_order_and_give_the_dominators", 500, |g| {
        let body = build(&g.draw(program));
        let limits = Limits { steps: u64::MAX, widen_after: u32::MAX };
        let default = solve(&Before, &body, limits);
        let order = g.draw(|g| shuffled(g, body.blocks.len()));
        let other = solve_in_order(&Before, &body, limits, &order);
        assert_eq!((&default.start, &default.end), (&other.start, &other.end));
        let doms = Dominators::new(&body);
        for b in body.block_ids() {
            for a in body.block_ids() {
                assert_eq!(
                    default.end[b.index()].0.contains(a.index()),
                    doms.dominates(a, b),
                    "{a} before {b}"
                );
            }
        }
    });
}

#[test]
fn liveness_does_not_depend_on_the_order_and_agrees_with_needed_values() {
    check("liveness_does_not_depend_on_the_order_and_agrees_with_needed_values", 500, |g| {
        let body = build(&g.draw(program));
        let limits = Limits { steps: u64::MAX, widen_after: u32::MAX };
        let default = solve(&Liveness, &body, limits);
        let order = g.draw(|g| shuffled(g, body.blocks.len()));
        let other = solve_in_order(&Liveness, &body, limits, &order);
        assert_eq!((&default.start, &default.end), (&other.start, &other.end));
        // A value live at a block boundary is needed.
        let needed = needed_values(&body);
        for state in default.start.iter().chain(&default.end) {
            for v in state.iter() {
                assert!(needed[v], "v{v} is live but not needed\n{}", body.dump());
            }
        }
        // An argument passed to a parameter live at the target is live at the end of the
        // edge's source, also where the arguments of a loop swap its parameters.
        for id in body.block_ids() {
            for (edge, kind) in body.block(id).term.edges() {
                for (param, arg) in body.bindings(edge, kind) {
                    if default.start[edge.block.index()].contains(param.index()) {
                        assert!(
                            default.end[id.index()].contains(arg.index()),
                            "{arg} is passed to the live {param} but is not live at the end of {id}\n{}",
                            body.dump()
                        );
                    }
                }
            }
        }
    });
}

#[test]
fn liveness_passes_block_parameters_as_one_parallel_copy() {
    // x = 1; y = 2; loop { x = y; y = 3 }; return x. The back edge passes the header's own
    // parameter for y to the one for x, so it is live at the end of the loop body. Both
    // orders of the parameters are tried.
    for first_exit in [false, true] {
        let mut b = Builder::new(FuncKey::default(), BodyKind::Function, Span::default());
        let none = Span::default();
        let (x, y) = (b.new_var("x"), b.new_var("y"));
        let entry = b.entry();
        let (header, body, exit) = (b.new_block(none), b.new_block(none), b.new_block(none));
        let input = b.intern("input");
        for (var, value) in [(x, 1), (y, 2)] {
            let v = b.constant(entry, Constant::Int(value), none);
            b.write_var(var, entry, v);
        }
        b.terminate(entry, Terminator::Goto(Edge::to(header)), none);
        let cond =
            b.define(header, none, |dst| Inst::Intrinsic { dst: Some(dst), name: input, args: vec![] });
        b.terminate(header, Terminator::Branch { cond, then: Edge::to(body), else_: Edge::to(exit) }, none);
        // Parameters are made in the order variables are first read, so lowering the exit
        // first puts the parameter for x before the one for y.
        for part in if first_exit { [true, false] } else { [false, true] } {
            if part {
                let result = b.read_var(x, exit);
                b.terminate(exit, Terminator::Return(vec![result]), none);
            } else {
                let v = b.read_var(y, body);
                b.write_var(x, body, v);
                let three = b.constant(body, Constant::Int(3), none);
                b.write_var(y, body, three);
                b.terminate(body, Terminator::Goto(Edge::to(header)), none);
            }
        }
        let ir = b.finish().unwrap();
        let live = solve(&Liveness, &ir, Limits::default());
        // Blocks are renumbered when the body is finished; find the back edge by what it
        // passes.
        let passed = ir.block_ids().find_map(|id| {
            ir.block(id).term.edges().find_map(|(edge, kind)| {
                let params = ir.params_of(edge.block);
                let mut bindings = ir.bindings(edge, kind);
                bindings.find(|(param, arg)| params.contains(arg) && param != arg).map(|(_, arg)| (id, arg))
            })
        });
        let (from, arg) = passed.unwrap_or_else(|| panic!("no parameter passed to another\n{}", ir.dump()));
        assert!(live.end[from.index()].contains(arg.index()), "{arg} is not live\n{}", ir.dump());
    }
}

/// The dominator analysis with states that say they weigh `W` units.
struct Heavy<const W: u32>;

#[derive(Clone, PartialEq, Debug)]
struct Weighed<const W: u32>(All);

impl<const W: u32> Lattice for Weighed<W> {
    fn join(&mut self, other: &Self) -> bool {
        self.0.join(&other.0)
    }

    fn weight(&self) -> u32 {
        W
    }
}

impl<const W: u32> Analysis for Heavy<W> {
    type State = Weighed<W>;
    const DIRECTION: Direction = Direction::Forward;

    fn bottom(&self, body: &Body) -> Weighed<W> {
        Weighed(Before.bottom(body))
    }

    fn boundary(&self, body: &Body) -> Weighed<W> {
        Weighed(Before.boundary(body))
    }

    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut Weighed<W>) {
        Before.transfer_block(body, block, &mut state.0);
    }
}

/// A visit counts against the budget of the file by the weight of the state it carries, so
/// that large states run out of the budget at the work they cost; the solver's own limit
/// and its results do not change.
#[test]
fn visits_count_against_the_budget_by_the_weight_of_their_state() {
    check("visits_count_against_the_budget_by_the_weight_of_their_state", 200, |g| {
        let body = build(&g.draw(program));
        let limits = Limits { steps: u64::MAX, widen_after: u32::MAX };
        let spent = |f: &dyn Fn()| {
            let limits = tx0_budget::Limits {
                steps: u64::MAX,
                optional: 0,
                memory: u64::MAX,
                time: std::time::Duration::from_secs(3600),
            };
            tx0_budget::scope_with(limits, || {
                f();
                tx0_budget::spent()
            })
        };
        let light = spent(&|| {
            let _ = solve(&Heavy::<1>, &body, limits);
        });
        let heavy = spent(&|| {
            let _ = solve(&Heavy::<50>, &body, limits);
        });
        assert_eq!(heavy, light * 50);
        let (a, b) = (solve(&Heavy::<1>, &body, limits), solve(&Heavy::<50>, &body, limits));
        assert_eq!(a.steps, b.steps);
        assert!(a.start.iter().zip(&b.start).all(|(x, y)| x.0 == y.0));
    });
}
