//! Conditions that earlier tests decide: a forward analysis of the comparisons that hold
//! on every path to a point, and the branches whose condition they settle.
//!
//! A fact is a comparison of two operands, each an SSA value or a constant, with the
//! truth it is known to have: `x < n` is true, `p == null` is false, `o instanceof T` is
//! true. Facts come from the edges of branches and meet by intersection. A value is
//! defined once, so a fact about it holds until the value is defined again, in the next
//! round of a loop, which drops the fact. A branch whose condition is a known fact, the
//! same comparison mirrored, or an equality with a constant other than the one the value
//! is known to equal, can go only one way.

use tx0_dataflow::{Analysis, Direction, Lattice, Limits, solve};
use tx0_ir::{BlockId, Body, Constant, Inst, OpKind, Span, Sym, Terminator, ValueId};

/// An operand of a comparison: a value, or a constant by its value, so that two literals
/// of the same constant compare as one.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Operand {
    Value(ValueId),
    Const(Constant),
}

/// A comparison, normalized so that mirrored forms are equal: `a > b` is `b < a`, and the
/// operands of `==` are ordered.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Test {
    Eq(Operand, Operand),
    Lt(Operand, Operand),
    Le(Operand, Operand),
    Is(ValueId, Sym),
    /// A boolean value itself.
    Truth(ValueId),
}

impl Test {
    fn mentions(&self, value: ValueId) -> bool {
        let is = |o: &Operand| *o == Operand::Value(value);
        match self {
            Self::Eq(a, b) | Self::Lt(a, b) | Self::Le(a, b) => is(a) || is(b),
            Self::Is(v, _) | Self::Truth(v) => *v == value,
        }
    }

    /// Whether the test mentions any of the `sorted` values.
    fn mentions_any(&self, sorted: &[ValueId]) -> bool {
        let is = |o: &Operand| matches!(o, Operand::Value(v) if sorted.binary_search(v).is_ok());
        match self {
            Self::Eq(a, b) | Self::Lt(a, b) | Self::Le(a, b) => is(a) || is(b),
            Self::Is(v, _) | Self::Truth(v) => sorted.binary_search(v).is_ok(),
        }
    }
}

fn operand(body: &Body, value: ValueId) -> Operand {
    match body.constant(value) {
        Some(c @ (Constant::Null | Constant::Bool(_) | Constant::Int(_) | Constant::Str(_))) => {
            Operand::Const(c.clone())
        }
        _ => Operand::Value(value),
    }
}

/// The test a branch condition makes, and whether it holds when the condition is true.
/// `!=` is the negation of `==`; `!` flips the truth.
pub(crate) fn test_of(body: &Body, cond: ValueId) -> Option<(Test, bool)> {
    match body.def_inst(cond) {
        Some(Inst::Op { op, args, .. }) => {
            let pair = || -> Option<(Operand, Operand)> {
                match body.list(*args) {
                    [a, b] => Some((operand(body, *a), operand(body, *b))),
                    _ => None,
                }
            };
            Some(match op {
                OpKind::Eq | OpKind::Ne => {
                    let (a, b) = pair()?;
                    let (a, b) = if a <= b { (a, b) } else { (b, a) };
                    (Test::Eq(a, b), *op == OpKind::Eq)
                }
                OpKind::Lt => {
                    let (a, b) = pair()?;
                    (Test::Lt(a, b), true)
                }
                OpKind::Gt => {
                    let (a, b) = pair()?;
                    (Test::Lt(b, a), true)
                }
                OpKind::Le => {
                    let (a, b) = pair()?;
                    (Test::Le(a, b), true)
                }
                OpKind::Ge => {
                    let (a, b) = pair()?;
                    (Test::Le(b, a), true)
                }
                OpKind::TypeIs(sym) => match body.list(*args) {
                    [v] => (Test::Is(*v, *sym), true),
                    _ => return None,
                },
                OpKind::Not => match body.list(*args) {
                    [v] => {
                        let (test, truth) = test_of(body, *v)?;
                        (test, !truth)
                    }
                    _ => return None,
                },
                _ => return None,
            })
        }
        Some(Inst::Const { .. }) => None,
        _ => Some((Test::Truth(cond), true)),
    }
}

/// A test known to have a truth, with the span of the branch that established it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Fact {
    pub(crate) test: Test,
    pub(crate) truth: bool,
    pub(crate) from: Span,
}

/// The facts that hold on every path to a point, sorted by test.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Facts(Vec<Fact>);

impl Lattice for Facts {
    /// One unit, and one more for each 16 facts, which every join and transfer walks.
    fn weight(&self) -> u32 {
        u32::try_from(1 + self.0.len() / 16).unwrap_or(u32::MAX)
    }

    /// Keeps the facts both sides hold, each from the earlier span. Both lists are sorted
    /// by test with each test once, so they are intersected in one merge, linear in their
    /// lengths rather than a search of the other list per fact.
    fn join(&mut self, other: &Self) -> bool {
        let before = self.0.len();
        let mut changed = false;
        let mut others = other.0.iter().peekable();
        self.0.retain_mut(|fact| {
            while others.next_if(|o| o.test < fact.test).is_some() {}
            match others.peek() {
                Some(o) if o.test == fact.test && o.truth == fact.truth => {
                    if o.from < fact.from {
                        fact.from = o.from;
                        changed = true;
                    }
                    true
                }
                _ => false,
            }
        });
        changed || self.0.len() != before
    }
}

impl Facts {
    /// What the facts say about a test: its truth and where it was established.
    pub(crate) fn decide(&self, test: &Test) -> Option<(bool, Span)> {
        if let Ok(i) = self.0.binary_search_by(|f| f.test.cmp(test)) {
            return Some((self.0[i].truth, self.0[i].from));
        }
        // `x == c` is false where `x == d` holds for another constant `d`.
        if let Test::Eq(a, b) = test {
            let (value, constant) = match (a, b) {
                (Operand::Value(_), Operand::Const(c)) => (a, c),
                (Operand::Const(c), Operand::Value(_)) => (b, c),
                _ => return None,
            };
            for fact in self.0.iter().filter(|f| f.truth) {
                if let Test::Eq(x, y) = &fact.test {
                    let other = match (x, y) {
                        (v, Operand::Const(d)) | (Operand::Const(d), v) if v == value => d,
                        _ => continue,
                    };
                    if other != constant {
                        return Some((false, fact.from));
                    }
                }
            }
        }
        None
    }

    fn insert(&mut self, test: Test, truth: bool, from: Span) {
        match self.0.binary_search_by(|f| f.test.cmp(&test)) {
            Ok(i) => self.0[i] = Fact { test, truth, from },
            Err(i) => self.0.insert(i, Fact { test, truth, from }),
        }
    }
}

/// The analysis, with the branches whose tests teach nothing: those of `assert`, which a
/// later `if` often repeats on purpose for when assertions are off.
struct Implied<'i>(&'i dyn Fn(Span) -> bool);

impl Analysis for Implied<'_> {
    type State = Facts;
    const DIRECTION: Direction = Direction::Forward;

    fn bottom(&self, _: &Body) -> Facts {
        Facts::default()
    }

    fn boundary(&self, _: &Body) -> Facts {
        Facts::default()
    }

    fn transfer_block(&self, body: &Body, block: BlockId, state: &mut Facts) {
        // The facts on the values the block defines are dropped in one pass over the
        // facts, rather than one pass per defined value.
        if state.0.is_empty() {
            return;
        }
        let mut defined: Vec<ValueId> =
            body.insts_of(block).iter().flat_map(|inst| body.defs(inst).iter().copied()).collect();
        if defined.is_empty() {
            return;
        }
        defined.sort_unstable();
        state.0.retain(|f| !f.test.mentions_any(&defined));
    }

    fn transfer_edge(&self, body: &Body, from: BlockId, edge: usize, state: &Facts) -> Option<Facts> {
        let block = body.block(from);
        let mut out = state.clone();
        match &block.term {
            Terminator::Branch { cond, .. } => {
                let taken = edge == 0;
                if let Some((test, truth)) = test_of(body, *cond).filter(|_| !(self.0)(block.term_span)) {
                    let holds = truth == taken;
                    if let Some((known, _)) = out.decide(&test)
                        && known != holds
                    {
                        return None;
                    }
                    out.insert(test, holds, block.term_span);
                }
            }
            Terminator::Call { call, .. } => {
                for &dst in body.list(call.dsts) {
                    out.0.retain(|f| !f.test.mentions(dst));
                }
            }
            _ => {}
        }
        Some(out)
    }
}

/// A branch whose condition earlier tests decide: its truth, and the span of the branch
/// whose test decided it.
pub(crate) type Decision = Option<(bool, Span)>;

/// Every branch of a body that the analysis reached, by span, with what earlier tests
/// decide about it. If the analysis does not finish, nothing is returned. Branches for
/// which `ignore` holds decide nothing.
pub(crate) fn decided(body: &Body, ignore: &dyn Fn(Span) -> bool) -> Vec<(Span, Decision)> {
    if !worth_solving(body) {
        return Vec::new();
    }
    let analysis = Implied(ignore);
    let results = solve(&analysis, body, Limits::default());
    let mut out = Vec::new();
    if !results.complete {
        return out;
    }
    let preds = body.predecessors();
    for id in body.block_ids() {
        let block = body.block(id);
        let Terminator::Branch { cond, .. } = &block.term else { continue };
        if id != BlockId::ENTRY && preds[id.index()].is_empty() {
            continue;
        }
        let mut state = results.start[id.index()].clone();
        analysis.transfer_block(body, id, &mut state);
        let decision = test_of(body, *cond)
            .and_then(|(test, truth)| state.decide(&test).map(|(known, from)| (known == truth, from)));
        out.push((block.term_span, decision));
    }
    out
}

/// Whether two branches of a body test the same thing, or the same value against
/// constants, which a decided branch needs.
fn worth_solving(body: &Body) -> bool {
    let mut keys: Vec<(Test, bool)> = Vec::new();
    for block in &body.blocks {
        let Terminator::Branch { cond, .. } = &block.term else { continue };
        let Some((test, _)) = test_of(body, *cond) else { continue };
        let key = match &test {
            Test::Eq(Operand::Value(v), Operand::Const(_))
            | Test::Eq(Operand::Const(_), Operand::Value(v)) => (Test::Truth(*v), true),
            _ => (test, false),
        };
        keys.push(key);
    }
    keys.sort();
    keys.windows(2).any(|pair| pair[0] == pair[1])
}
