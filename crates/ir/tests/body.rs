//! Hand-built bodies: the dump, exceptional edges, the fingerprint and the verifier's
//! complaints.

use tx0_ir::{
    BodyKind, Builder, Callee, Constant, Edge, FuncKey, OpKind, ParamKind, Place, Span, Terminator, verify,
};

/// `func f(p *T) (r int) { defer g(); x := 1; if p.ok { x = h(x) }; return x }`, with the
/// call of `h` continuing at a handler that throws again.
fn sample(spans: bool, name: &str) -> tx0_ir::Body {
    let span = |a, b| if spans { Span::new(a, b) } else { Span::default() };
    let mut b =
        Builder::new(FuncKey { package: "p".into(), path: "f".into() }, BodyKind::Function, span(0, 90));
    let p = b.add_param("p", ParamKind::Positional, span(7, 8));
    let x = b.new_var(name);
    let entry = b.entry();
    let one = b.constant(entry, Constant::Int(1), span(30, 31));
    b.write_var(x, entry, one);
    let ok = b.intern("ok");
    let cond = b.load(entry, Place::Field { base: p, field: ok }, span(40, 44));
    let (then, join) = (b.new_block(span(45, 60)), b.new_block(span(60, 90)));
    let (handler, thrown) = b.new_handler_block(span(0, 90));
    b.terminate(
        entry,
        Terminator::Branch { cond, then: Edge::to(then), else_: Edge::to(join) },
        Span::default(),
    );
    b.seal(then);
    let h = b.intern("p.h");
    let arg = b.read_var(x, then);
    let (after, results) =
        b.call(then, Callee::Static(h), vec![arg], 1, Some(Edge::to(handler)), span(50, 54));
    b.write_var(x, after, results[0]);
    b.terminate(after, Terminator::Goto(Edge::to(join)), Span::default());
    b.seal(join);
    b.seal(handler);
    let result = b.read_var(x, join);
    let two = b.constant(join, Constant::Int(2), span(70, 71));
    let sum = b.op(join, OpKind::Add, vec![result, two], span(65, 75));
    b.terminate(join, Terminator::Return(vec![sum]), Span::default());
    b.terminate(handler, Terminator::Throw(thrown), Span::default());
    b.finish().unwrap()
}

#[test]
fn dump() {
    let body = sample(true, "x");
    verify(&body).unwrap();
    assert_eq!(
        body.dump(),
        "Function p.f(p) flags(handlers)
b0(v0 p):
  v1 = const 1  // x
  v2 = load v0.ok
  branch v2, b1, b4(v1)
b1:
  call p.h(v1) -> v3 then b3 unwind b2
b2(v4):
  throw v4
b3:
  goto b4(v3)
b4(v5 x):
  v6 = const 2
  v7 = add v5, v6
  return v7
"
    );
}

#[test]
fn fingerprints_ignore_positions_and_names() {
    let a = sample(true, "x");
    assert_eq!(a.fingerprint(), sample(false, "x").fingerprint());
    assert_eq!(a.fingerprint(), sample(true, "renamed").fingerprint());
    let mut changed = a.clone();
    let first = changed.blocks[4].first as usize;
    changed.insts[first] = tx0_ir::Inst::Const { dst: tx0_ir::ValueId(6), value: Constant::Int(3) };
    assert_ne!(a.fingerprint(), changed.fingerprint());
}

#[test]
fn the_verifier_finds_broken_invariants() {
    let good = sample(true, "x");
    let expect = |body: &tx0_ir::Body, text: &str| {
        let error = verify(body).expect_err(text).to_string();
        assert!(error.contains(text), "{error}");
    };

    let mut missing_arg = good.clone();
    let Terminator::Goto(edge) = &mut missing_arg.blocks[3].term else { panic!() };
    edge.args = tx0_ir::List::EMPTY;
    expect(&missing_arg, "passes 0 arguments for 1 parameters");

    let mut use_before_def = good.clone();
    let second = use_before_def.blocks[4].first as usize + 1;
    let tx0_ir::Inst::Op { args, .. } = use_before_def.insts[second] else { panic!() };
    use_before_def.operands[args.start as usize + 1] = tx0_ir::ValueId(7);
    expect(&use_before_def, "does not dominate");

    let mut not_dominated = good.clone();
    not_dominated.operands.push(tx0_ir::ValueId(3));
    let start = u32::try_from(not_dominated.operands.len() - 1).unwrap();
    not_dominated.blocks[4].term = Terminator::Return(tx0_ir::List { start, len: 1 });
    expect(&not_dominated, "does not dominate");

    let mut unreachable = good.clone();
    unreachable.blocks[0].term = Terminator::Return(tx0_ir::List::EMPTY);
    expect(&unreachable, "unreachable");

    let mut to_entry = good;
    to_entry.blocks[3].term = Terminator::Goto(Edge::to(tx0_ir::BlockId::ENTRY));
    expect(&to_entry, "entry block is a jump target");
}

#[test]
fn reads_without_a_definition_are_undefined() {
    let mut b = Builder::new(FuncKey::default(), BodyKind::Function, Span::default());
    let x = b.new_var("x");
    let entry = b.entry();
    let (then, join) = (b.new_block(Span::default()), b.new_block(Span::default()));
    let cond = b.constant(entry, Constant::Bool(true), Span::default());
    b.terminate(
        entry,
        Terminator::Branch { cond, then: Edge::to(then), else_: Edge::to(join) },
        Span::default(),
    );
    b.seal(then);
    let one = b.constant(then, Constant::Int(1), Span::default());
    b.write_var(x, then, one);
    b.terminate(then, Terminator::Goto(Edge::to(join)), Span::default());
    b.seal(join);
    let value = b.read_var(x, join);
    b.terminate(join, Terminator::Return(vec![value]), Span::default());
    let body = b.finish().unwrap();
    verify(&body).unwrap();
    assert_eq!(
        body.dump(),
        "Function (x)
b0:
  v0 = const undef
  v1 = const true
  branch v1, b1, b2(v0)
b1:
  v2 = const 1  // x
  goto b2(v2)
b2(v3 x):
  return v3
"
        .replace("(x)", "()")
    );
}
