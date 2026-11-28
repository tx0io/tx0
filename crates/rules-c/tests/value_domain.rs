//! The value analysis of `tx0-deep` as a domain of the interprocedural scheduler, on C
//! bodies: latent issues travel up through callers that pass their own parameters.

use tx0_deep::domain::{DomainLang, ValueDomain, cond};
use tx0_deep::record::Cond;
use tx0_interproc::{Bodies, CallGraph, CallTargets, FuncNode, Store, Targets, solve_cold};
use tx0_ir::{Body, Callee, FuncKey, Inst, ValueId};
use tx0_summary::{IssueKind, Summary};

struct AllInts;

impl DomainLang for AllInts {
    fn int_param(&self, _: &Body, _: usize) -> bool {
        true
    }

    fn int_return(&self, _: &Body) -> bool {
        false
    }

    fn indexes_sequence(&self, _: &Body, _: ValueId) -> bool {
        true
    }
}

struct Lowered(Vec<Body>);

impl Bodies for Lowered {
    fn with_body(&self, func: &FuncKey, f: &mut dyn FnMut(&Body)) -> bool {
        match self.0.iter().find(|b| &b.func == func) {
            Some(b) => {
                f(b);
                true
            }
            None => false,
        }
    }
}

const SOURCE: &str = r"
int average(int total, int count) { return total / count; }
int scaled(int total, int count) { return average(total, count) * 2; }
int twice(int a, int b) { return scaled(b, a) + scaled(b, a); }
int maybe(int t, int c, int on) { if (on) return average(t, c); return 0; }
int at(const int *xs, int i) { return xs[i]; }
";

fn latent(summary: &Summary) -> Vec<(IssueKind, Cond, u8)> {
    summary
        .specs
        .iter()
        .flat_map(|s| &s.latent)
        .filter_map(|l| Some((l.kind.clone(), cond(l.when.atoms.first()?)?, l.level)))
        .collect()
}

#[test]
fn latent_issues_are_lifted_bottom_up() {
    let tree = tx0_c::parse(SOURCE.as_bytes());
    let bodies: Vec<Body> =
        tx0_c_rules::lower::Lowered::new(&tree).bodies.into_iter().map(|b| b.body).collect();
    let keys: Vec<FuncKey> = bodies.iter().map(|b| b.func.clone()).collect();
    let nodes: Vec<FuncNode> = bodies
        .iter()
        .map(|b| {
            let mut sites = Vec::new();
            for inst in &b.insts {
                if let Inst::Call(call) = inst
                    && let Callee::Static(sym) = call.callee
                {
                    let name = b.symbol(sym);
                    let targets = keys.iter().filter(|k| &*k.path == name).cloned().collect();
                    sites.push(CallTargets { site: call.site, targets: Targets::known(targets) });
                }
            }
            FuncNode { key: b.func.clone(), body: b.fingerprint(), sites }
        })
        .collect();
    let mut graph = CallGraph::new();
    graph.set_file("a.c", nodes);
    let mut store = Store::new();
    let lang = AllInts;
    solve_cold(&graph, &ValueDomain { lang: &lang }, &Lowered(bodies), &mut store, 2);
    let of = |name: &str| {
        let key = keys.iter().find(|k| &*k.path == name).expect("function exists");
        latent(store.get(key).expect("solved"))
    };
    assert_eq!(of("average"), vec![(IssueKind::DivZero, Cond::Zero(1), 0)]);
    assert_eq!(of("scaled"), vec![(IssueKind::DivZero, Cond::Zero(1), 1)]);
    // `twice` passes its first parameter as the count, two calls down.
    assert_eq!(of("twice"), vec![(IssueKind::DivZero, Cond::Zero(0), 2)]);
    // The call is not on every path.
    assert_eq!(of("maybe"), vec![]);
    let at = of("at");
    assert!(at.contains(&(IssueKind::OutOfBounds, Cond::Negative(1), 0)), "{at:?}");
    assert!(at.contains(&(IssueKind::OutOfBounds, Cond::PastEnd { index: 1, array: 0 }, 0)), "{at:?}");
}
