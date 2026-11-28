//! The public interface, as the symbolic engine uses it.

use tx0_sym::solve::{Budget, Solver};
use tx0_sym::{Maps, PMap, Sort, TermId, Terms};

#[test]
fn terms_maps_and_solver_fit_together() {
    let mut terms = Terms::new();
    let x = terms.var(Sort::Int(32), 0);
    let one = terms.int(32, 1);
    let x1 = terms.add(x, one);
    assert_eq!(terms.add(x, one), x1, "hash-consed");

    let mut maps: Maps<TermId> = Maps::new();
    let env = maps.insert(PMap::EMPTY, 7, x1);
    assert_eq!(maps.get(env, 7), Some(x1));
    assert!(PMap::<TermId>::EMPTY.is_empty());

    let mut solver = Solver::new();
    let c = terms.slt(x, x1);
    solver.push(c);
    let _ = solver.check(&terms, Budget::QUERY);
    solver.pop();
    assert_eq!(solver.depth(), 0);
}
