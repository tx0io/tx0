//! The analysis as a domain of the interprocedural scheduler: summaries solved bottom-up
//! over a call graph of two files, then the findings of a caller in another file.

use std::collections::HashMap;

use tx0_interproc::{Bodies, CallGraph, CallTargets, FuncNode, Store, Targets, solve_cold, update};
use tx0_ir::{
    BlockId, Body, BodyKind, Builder, Call, Callee, Constant, Edge, FuncKey, ParamKind, Place, Pooled, Span,
    Terminator,
};
use tx0_nullflow::{CallInfo, Kind, Lang, NullDomain, Nullness, Source, StoreCallees, analyze};

const LANG: Lang = Lang {
    truthiness: false,
    receiver_deref: true,
    index_deref: true,
    assertions: &[],
    dunder_safe: false,
    awaits: &[],
    null_safe: &[],
};

fn key(package: &str, path: &str) -> FuncKey {
    FuncKey { package: package.into(), path: path.into() }
}

/// `find(p)`: returns null on one path, a fresh object on the other.
fn find(nullable: bool) -> Body {
    let at = Span::new(0, 1);
    let mut b = Builder::new(key("a", "find"), BodyKind::Function, at);
    b.add_param("p", ParamKind::Positional, at);
    let c = b.intrinsic(BlockId::ENTRY, "choice", Vec::new(), at);
    let yes = b.new_block(at);
    let no = b.new_block(at);
    b.terminate(BlockId::ENTRY, Terminator::Branch { cond: c, then: Edge::to(yes), else_: Edge::to(no) }, at);
    b.seal(yes);
    b.seal(no);
    let written = Span::new(2, 3);
    let v = if nullable { b.constant(yes, Constant::Null, written) } else { b.alloc(yes, None, written) };
    b.terminate(yes, Terminator::Return(vec![v]), at);
    let o = b.alloc(no, None, at);
    b.terminate(no, Terminator::Return(vec![o]), at);
    b.finish().unwrap()
}

/// `name()`: `find(1).name`.
fn name() -> Body {
    let at = Span::new(10, 20);
    let mut b = Builder::new(key("b", "name"), BodyKind::Function, at);
    let one = b.constant(BlockId::ENTRY, Constant::Int(1), at);
    let callee = Callee::Static(b.intern("a.find"));
    let (block, dsts) = b.call(BlockId::ENTRY, callee, vec![one], 1, None, at);
    let field = b.intern("name");
    let v = b.load(block, Place::Field { base: dsts[0], field }, Span::new(12, 18));
    b.terminate(block, Terminator::Return(vec![v]), at);
    b.finish().unwrap()
}

struct Files(HashMap<FuncKey, Body>);

impl Bodies for Files {
    fn with_body(&self, func: &FuncKey, f: &mut dyn FnMut(&Body)) -> bool {
        self.0.get(func).map(f).is_some()
    }
}

fn no_models(_: &Body, _: &Call<Pooled>) -> Option<CallInfo> {
    None
}

fn node(body: &Body, sites: Vec<CallTargets>) -> FuncNode {
    FuncNode { key: body.func.clone(), body: body.fingerprint(), sites }
}

#[test]
fn a_null_returned_in_one_file_is_found_where_another_file_dereferences_it() {
    let mut graph = CallGraph::new();
    let (f, n) = (find(true), name());
    graph.set_file("a.x", vec![node(&f, Vec::new())]);
    let sites = vec![CallTargets { site: 0, targets: Targets::known(vec![key("a", "find")]) }];
    graph.set_file("b.x", vec![node(&n, sites)]);
    let mut files = Files(HashMap::from([(f.func.clone(), f), (n.func.clone(), n.clone())]));
    let domain = NullDomain { lang: LANG, models: no_models };
    let mut store = Store::new();
    solve_cold(&graph, &domain, &files, &mut store, 2);

    let found = CallInfo::from_summary(store.get(&key("a", "find")).unwrap(), Source::Project, String::new());
    assert_eq!(found.ret, Nullness::MaybeNull);

    let targets = |site: u32| (site == 0).then(|| Targets::known(vec![key("a", "find")]));
    let callees = StoreCallees { targets: &targets, store: &store, models: &no_models };
    let findings = analyze(&n, &LANG, &callees).findings;
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(matches!(&findings[0].kind, Kind::ResultDeref { callee, .. } if callee == "find"));

    // After an edit that makes `find` never return null, an update brings the store to
    // the same state as a cold solve, and the finding is gone.
    let f2 = find(false);
    let changed = graph.set_file("a.x", vec![node(&f2, Vec::new())]);
    files.0.insert(f2.func.clone(), f2);
    update(&graph, &domain, &files, &mut store, &changed, 2);
    let callees = StoreCallees { targets: &targets, store: &store, models: &no_models };
    assert!(analyze(&n, &LANG, &callees).findings.is_empty());
}
