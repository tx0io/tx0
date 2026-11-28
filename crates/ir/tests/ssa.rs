//! SSA construction on random programs: the built bodies verify, keep no parameter that
//! receives a single value, compute what the programs compute, and have the dominators of
//! a naive reference.

use std::collections::HashMap;

use tx0_ir::{
    BlockId, Body, BodyKind, Builder, Callee, Constant, Dominators, Edge, FuncKey, Inst, OpKind, Span,
    Terminator, ValueId, Var, verify,
};
use tx0_testkit::{Gen, check};

#[derive(Clone, Debug)]
enum Stmt {
    Set(usize, i64),
    Add(usize, usize, i64),
    /// `x = f(y)`, where `f(y) = 2y + 1`.
    Call(usize, usize),
}

#[derive(Clone, Debug)]
enum Exit {
    Goto(usize),
    /// On the next input bit.
    Branch(usize, usize),
    Return(usize),
}

#[derive(Clone, Debug)]
struct Program {
    vars: usize,
    blocks: Vec<(Vec<Stmt>, Exit)>,
    /// Seal each block as soon as its last predecessor is built, rather than at the end.
    seal_early: bool,
}

fn program(g: &mut Gen) -> Program {
    let vars = g.int_in(1..=4usize);
    let count = g.int_in(1..=8usize);
    let target = |g: &mut Gen| g.int_in(1..=count.max(2) - 1).min(count - 1).max(usize::from(count > 1));
    let blocks = (0..count)
        .map(|_| {
            let stmts = g.vec(0..=4, |g| match g.below(3) {
                0 => Stmt::Set(g.index(vars), g.int_in(-3..=3)),
                1 => Stmt::Add(g.index(vars), g.index(vars), g.int_in(-3..=3)),
                _ => Stmt::Call(g.index(vars), g.index(vars)),
            });
            let exit = if count == 1 {
                Exit::Return(g.index(vars))
            } else {
                match g.below(3) {
                    0 => Exit::Goto(target(g)),
                    1 => Exit::Branch(target(g), target(g)),
                    _ => Exit::Return(g.index(vars)),
                }
            };
            (stmts, exit)
        })
        .collect();
    Program { vars, blocks, seal_early: g.bool() }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Returned(Option<i64>),
    Running,
}

const STEPS: usize = 200;

fn f(x: Option<i64>) -> Option<i64> {
    x.map(|x| x.wrapping_mul(2).wrapping_add(1))
}

fn run_program(program: &Program, inputs: &[bool]) -> Outcome {
    let mut vars: Vec<Option<i64>> = vec![None; program.vars];
    let mut inputs = inputs.iter();
    let mut block = 0;
    for _ in 0..STEPS {
        let (stmts, exit) = &program.blocks[block];
        for stmt in stmts {
            match *stmt {
                Stmt::Set(x, c) => vars[x] = Some(c),
                Stmt::Add(x, y, c) => vars[x] = vars[y].map(|v| v.wrapping_add(c)),
                Stmt::Call(x, y) => vars[x] = f(vars[y]),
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
            Exit::Return(x) => return Outcome::Returned(vars[x]),
        };
    }
    Outcome::Running
}

fn build(program: &Program) -> Body {
    let mut b =
        Builder::new(FuncKey { package: "p".into(), path: "f".into() }, BodyKind::Function, Span::default());
    let vars: Vec<Var> = (0..program.vars).map(|i| b.new_var(&format!("x{i}"))).collect();
    let mut blocks = vec![b.entry()];
    blocks.extend((1..program.blocks.len()).map(|_| b.new_block(Span::default())));
    // The block after which each block has all its predecessors.
    let mut last_pred = vec![None; program.blocks.len()];
    for (i, (_, exit)) in program.blocks.iter().enumerate() {
        match *exit {
            Exit::Goto(t) => last_pred[t] = Some(i),
            Exit::Branch(t, e) => {
                last_pred[t] = Some(i);
                last_pred[e] = Some(i);
            }
            Exit::Return(_) => {}
        }
    }
    let input = b.intern("input");
    let callee = b.intern("f");
    for (i, (stmts, exit)) in program.blocks.iter().enumerate() {
        let mut at = blocks[i];
        for stmt in stmts {
            match *stmt {
                Stmt::Set(x, c) => {
                    let v = b.constant(at, Constant::Int(c), Span::default());
                    b.write_var(vars[x], at, v);
                }
                Stmt::Add(target, source, amount) => {
                    let operand = b.read_var(vars[source], at);
                    let amount = b.constant(at, Constant::Int(amount), Span::default());
                    let sum = b.op(at, OpKind::Add, vec![operand, amount], Span::default());
                    b.write_var(vars[target], at, sum);
                }
                Stmt::Call(x, y) => {
                    let y = b.read_var(vars[y], at);
                    let (next, results) =
                        b.call(at, Callee::Static(callee), vec![y], 1, None, Span::default());
                    at = next;
                    b.write_var(vars[x], at, results[0]);
                }
            }
        }
        let term = match *exit {
            Exit::Goto(t) => Terminator::Goto(Edge::to(blocks[t])),
            Exit::Branch(t, e) => {
                let cond = b.define(at, Span::default(), |dst| Inst::Intrinsic {
                    dst: Some(dst),
                    name: input,
                    args: vec![],
                });
                Terminator::Branch { cond, then: Edge::to(blocks[t]), else_: Edge::to(blocks[e]) }
            }
            Exit::Return(x) => Terminator::Return(vec![b.read_var(vars[x], at)]),
        };
        b.terminate(at, term, Span::default());
        if program.seal_early {
            for (j, last) in last_pred.iter().enumerate() {
                if *last == Some(i) && j != 0 {
                    b.seal(blocks[j]);
                }
            }
        }
    }
    b.finish().expect("every block is terminated")
}

fn run_body(body: &Body, inputs: &[bool]) -> Outcome {
    let mut env: HashMap<ValueId, Option<i64>> = HashMap::new();
    let mut inputs = inputs.iter();
    let mut block = BlockId::ENTRY;
    let mut args: Vec<Option<i64>> = Vec::new();
    for _ in 0..STEPS * 8 {
        let data = body.block(block);
        for (&param, &arg) in body.list(data.params).iter().zip(&args) {
            env.insert(param, arg);
        }
        for inst in body.insts_of(block) {
            match inst {
                Inst::Const { dst, value } => {
                    let v = match value {
                        Constant::Int(c) => Some(*c),
                        Constant::Undef => None,
                        other => panic!("unexpected constant {other:?}"),
                    };
                    env.insert(*dst, v);
                }
                Inst::Op { dst, op: OpKind::Add, args } => {
                    let args = body.list(*args);
                    let v = env[&args[0]].zip(env[&args[1]]).map(|(a, b)| a.wrapping_add(b));
                    env.insert(*dst, v);
                }
                Inst::Call(call) => {
                    env.insert(body.list(call.dsts)[0], f(env[&body.list(call.args)[0]]));
                }
                Inst::Intrinsic { dst: Some(dst), .. } => {
                    env.insert(*dst, Some(i64::from(*inputs.next().unwrap_or(&false))));
                }
                other => panic!("unexpected instruction {other:?}"),
            }
        }
        let edge = match &data.term {
            Terminator::Goto(edge) => edge,
            Terminator::Branch { cond, then, else_ } => {
                if env[cond] == Some(1) {
                    then
                } else {
                    else_
                }
            }
            Terminator::Call { call, normal, .. } => {
                env.insert(body.list(call.dsts)[0], f(env[&body.list(call.args)[0]]));
                normal
            }
            Terminator::Return(values) => return Outcome::Returned(env[&body.list(*values)[0]]),
            other => panic!("unexpected terminator {other:?}"),
        };
        args = body.list(edge.args).iter().map(|a| env[a]).collect();
        block = edge.block;
    }
    Outcome::Running
}

#[test]
fn built_bodies_verify_and_compute_what_the_program_does() {
    check("built_bodies_verify_and_compute_what_the_program_does", 500, |g| {
        let program = g.draw(program);
        let inputs = g.draw(|g| g.vec(0..=16, Gen::bool));
        let body = build(&program);
        if let Err(error) = verify(&body) {
            panic!("{error}\n{}", body.dump());
        }
        let expected = run_program(&program, &inputs);
        if let Outcome::Returned(_) = expected {
            assert_eq!(run_body(&body, &inputs), expected, "\n{}", body.dump());
        }
    });
}

#[test]
fn no_parameter_receives_a_single_value() {
    check("no_parameter_receives_a_single_value", 300, |g| {
        let body = build(&g.draw(program));
        let preds = body.predecessors();
        for id in body.block_ids().skip(1) {
            let block = body.block(id);
            for (index, &param) in body.list(block.params).iter().enumerate() {
                let mut incoming: Vec<ValueId> = Vec::new();
                for &pred in &preds[id.index()] {
                    for (edge, _) in body.block(pred).term.edges() {
                        let args = body.list(edge.args);
                        if edge.block == id && args[index] != param && !incoming.contains(&args[index]) {
                            incoming.push(args[index]);
                        }
                    }
                }
                assert!(incoming.len() >= 2, "{param} of {id} receives {incoming:?}\n{}", body.dump());
            }
        }
    });
}

/// Blocks reachable from the entry without passing `avoid`.
fn reachable_without(body: &Body, avoid: Option<BlockId>) -> Vec<bool> {
    let mut seen = vec![false; body.blocks.len()];
    if avoid == Some(BlockId::ENTRY) {
        return seen;
    }
    let mut stack = vec![BlockId::ENTRY];
    seen[0] = true;
    while let Some(b) = stack.pop() {
        for s in body.block(b).term.successors() {
            if Some(s) != avoid && !seen[s.index()] {
                seen[s.index()] = true;
                stack.push(s);
            }
        }
    }
    seen
}

#[test]
fn dominators_match_a_naive_reference() {
    check("dominators_match_a_naive_reference", 300, |g| {
        let body = build(&g.draw(program));
        let doms = Dominators::new(&body);
        let all = reachable_without(&body, None);
        for a in body.block_ids() {
            let without = reachable_without(&body, Some(a));
            for b in body.block_ids() {
                let expected = all[b.index()] && all[a.index()] && (a == b || !without[b.index()]);
                assert_eq!(doms.dominates(a, b), expected, "{a} dominates {b}?\n{}", body.dump());
            }
        }
        // Blocks are numbered in reverse postorder, so a dominator comes first.
        for b in body.block_ids() {
            if let Some(d) = doms.idom(b) {
                assert!(d < b);
            }
        }
    });
}

#[test]
fn building_twice_gives_equal_bodies() {
    check("building_twice_gives_equal_bodies", 100, |g| {
        let program = g.draw(program);
        let (a, b) = (build(&program), build(&program));
        assert_eq!(a, b);
        assert_eq!(a.dump(), b.dump());
        assert_eq!(a.fingerprint(), b.fingerprint());
    });
}
