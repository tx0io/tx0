//! Constant values, with small sets of strings.
//!
//! The analysis is sparse: SSA values are defined once, so each has one fact for the
//! whole body. It is conditional, after Wegman and Zadeck: an edge counts only once its
//! block is reachable and its condition can hold, so a branch on a constant leaves the
//! other side unreachable and its definitions out of the joins. Blocks are evaluated in
//! reverse postorder, round after round, until nothing changes.

use tx0_ir::{BlockId, Body, Constant, Inst, OpKind, Pooled, Terminator, ValueId};

use crate::graph::Preds;
use crate::solver::Lattice;

/// The most strings a fact holds before it becomes [`Value::Unknown`].
pub const MAX_STRINGS: usize = 8;

/// The longest string a fact holds before it becomes [`Value::Unknown`]. Concatenation can
/// double a string with every statement, as `s = s + s` does.
pub(crate) const MAX_STRING_BYTES: usize = 4096;

/// What a value can be.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Value {
    /// No definition has been reached yet: the value is not computed on any path seen.
    Unreached,
    Null,
    Bool(bool),
    Int(i64),
    /// One of these strings, sorted, at most [`MAX_STRINGS`].
    Strings(Vec<Box<[u8]>>),
    /// Any value.
    Unknown,
}

impl Value {
    fn string(bytes: &[u8]) -> Self {
        Self::Strings(vec![bytes.into()])
    }

    fn of_constant(constant: &Constant) -> Self {
        match constant {
            Constant::Null => Self::Null,
            Constant::Bool(b) => Self::Bool(*b),
            Constant::Int(i) => Self::Int(*i),
            Constant::Str(bytes) => Self::string(bytes),
            Constant::Undef | Constant::Number(_) | Constant::Zero | Constant::Func(_) => Self::Unknown,
        }
    }

    /// Whether the value is one known constant.
    #[must_use]
    pub fn is_single(&self) -> bool {
        match self {
            Self::Null | Self::Bool(_) | Self::Int(_) => true,
            Self::Strings(strings) => strings.len() == 1,
            Self::Unreached | Self::Unknown => false,
        }
    }

    /// Whether the value can equal the constant, as far as is known.
    fn may_equal(&self, constant: &Constant) -> bool {
        match (self, Self::of_constant(constant)) {
            (Self::Unreached, _) => false,
            (Self::Strings(ours), Self::Strings(theirs)) => ours.iter().any(|s| theirs.contains(s)),
            (_, Self::Unknown) | (Self::Unknown, _) => true,
            (ours, theirs) => *ours == theirs,
        }
    }
}

impl Lattice for Value {
    fn join(&mut self, other: &Self) -> bool {
        let joined = match (&*self, other) {
            (_, Self::Unreached) => return false,
            (Self::Unreached, _) => other.clone(),
            (a, b) if a == b => return false,
            (Self::Strings(a), Self::Strings(b)) => {
                let mut all: Vec<Box<[u8]>> = a.iter().chain(b).cloned().collect();
                all.sort();
                all.dedup();
                if all.len() > MAX_STRINGS { Self::Unknown } else { Self::Strings(all) }
            }
            _ => Self::Unknown,
        };
        let changed = joined != *self;
        *self = joined;
        changed
    }
}

/// The constant facts of a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constants {
    values: Vec<Value>,
    reachable: Vec<bool>,
    complete: bool,
}

impl Constants {
    /// The fact about a value. Values in unreachable blocks are [`Value::Unreached`].
    #[must_use]
    pub fn value(&self, value: ValueId) -> &Value {
        if self.complete { &self.values[value.index()] } else { &Value::Unknown }
    }

    /// Whether a block can run, as far as constant conditions tell.
    #[must_use]
    pub fn is_reachable(&self, block: BlockId) -> bool {
        !self.complete || self.reachable[block.index()]
    }

    /// Whether the analysis finished within its step limit. If not, every value is
    /// unknown and every block reachable.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.complete
    }
}

/// Computes the constant facts of a body, giving up after `max_steps` instruction
/// evaluations.
#[must_use]
pub fn constants(body: &Body, max_steps: u64) -> Constants {
    let mut values = vec![Value::Unreached; body.values.len()];
    let mut reachable = vec![false; body.blocks.len()];
    // Whether each edge can be taken, indexed by block and edge position.
    let mut taken: Vec<Vec<bool>> = body.blocks.iter().map(|b| vec![false; b.term.edges().count()]).collect();
    if body.blocks.is_empty() {
        return Constants { values, reachable, complete: true };
    }
    reachable[0] = true;
    for &param in body.params_of(BlockId::ENTRY) {
        values[param.index()] = Value::Unknown;
    }
    let preds = Preds::new(body);
    let mut steps = 0u64;
    let mut changed = true;
    while changed {
        tx0_budget::check();
        changed = false;
        for id in body.block_ids() {
            if !reachable[id.index()] {
                continue;
            }
            let block = body.block(id);
            steps += 1 + u64::from(block.len);
            if steps > max_steps {
                return Constants { values, reachable, complete: false };
            }
            if id != BlockId::ENTRY {
                changed |= join_params(body, id, preds.edges_into(id), &taken, &mut values);
            }
            for inst in body.insts_of(id) {
                if let Inst::Call(call) = inst {
                    for &dst in body.list(call.dsts) {
                        changed |= values[dst.index()].join(&Value::Unknown);
                    }
                } else if let Some(dst) = inst.single_def() {
                    let value = evaluate(body, inst, &values);
                    changed |= values[dst.index()].join(&value);
                }
            }
            if let Terminator::Call { call, .. } = &block.term {
                for &dst in body.list(call.dsts) {
                    changed |= values[dst.index()].join(&Value::Unknown);
                }
            }
            for (i, (edge, _)) in block.term.edges().enumerate() {
                if !taken[id.index()][i] && can_take(&block.term, i, &values) {
                    taken[id.index()][i] = true;
                    reachable[edge.block.index()] = true;
                    changed = true;
                }
            }
        }
    }
    Constants { values, reachable, complete: true }
}

/// Joins into each parameter of `block` the arguments of the edges that can be taken.
fn join_params(
    body: &Body,
    block: BlockId,
    edges: &[(BlockId, u32)],
    taken: &[Vec<bool>],
    values: &mut [Value],
) -> bool {
    let params = body.params_of(block);
    let mut changed = false;
    for &(pred, i) in edges {
        let i = i as usize;
        let Some((edge, kind)) = body.block(pred).term.edge(i) else { continue };
        if !taken[pred.index()][i] {
            continue;
        }
        let offset = usize::from(kind == tx0_ir::EdgeKind::Unwind);
        if offset == 1 {
            changed |= values[params[0].index()].join(&Value::Unknown);
        }
        for (j, &arg) in body.list(edge.args).iter().enumerate() {
            let value = values[arg.index()].clone();
            changed |= values[params[j + offset].index()].join(&value);
        }
    }
    changed
}

fn can_take(term: &Terminator<Pooled>, edge: usize, values: &[Value]) -> bool {
    match term {
        Terminator::Branch { cond, .. } => match &values[cond.index()] {
            Value::Bool(b) => *b == (edge == 0),
            Value::Unreached => false,
            _ => true,
        },
        Terminator::Switch { on, arms, .. } => {
            let on = &values[on.index()];
            if *on == Value::Unreached {
                return false;
            }
            match arms.get(edge) {
                Some((constant, _)) => on.may_equal(constant),
                // The default is taken unless the value is a single constant of an arm.
                None => !(on.is_single() && arms.iter().any(|(c, _)| Value::of_constant(c) == *on)),
            }
        }
        _ => true,
    }
}

fn evaluate(body: &Body, inst: &Inst<Pooled>, values: &[Value]) -> Value {
    match inst {
        Inst::Const { value, .. } => Value::of_constant(value),
        Inst::Op { op, args, .. } => {
            let operands: Vec<&Value> = body.list(*args).iter().map(|a| &values[a.index()]).collect();
            if operands.iter().any(|v| **v == Value::Unreached) {
                return Value::Unreached;
            }
            operation(*op, &operands)
        }
        _ => Value::Unknown,
    }
}

fn operation(op: OpKind, operands: &[&Value]) -> Value {
    use Value::{Bool, Int, Null, Strings, Unknown};
    match (op, operands) {
        (OpKind::Neg, [Int(a)]) => a.checked_neg().map_or(Unknown, Int),
        (OpKind::BitNot, [Int(a)]) => Int(!a),
        (OpKind::Not, [Bool(a)]) => Bool(!a),
        (OpKind::Add, [Strings(a), Strings(b)]) => {
            let longest = |v: &[Box<[u8]>]| v.iter().map(|x| x.len()).max().unwrap_or(0);
            if longest(a) + longest(b) > MAX_STRING_BYTES {
                return Unknown;
            }
            let mut all: Vec<Box<[u8]>> =
                a.iter().flat_map(|x| b.iter().map(move |y| [&x[..], &y[..]].concat().into())).collect();
            all.sort();
            all.dedup();
            if all.len() > crate::constants::MAX_STRINGS { Unknown } else { Strings(all) }
        }
        (_, [Int(a), Int(b)]) => integer(op, *a, *b),
        (OpKind::Eq | OpKind::Ne, [a, b]) => {
            let equal = match (a, b) {
                (Strings(x), Strings(y)) if x.len() == 1 && y.len() == 1 => Some(x == y),
                (Strings(x), Strings(y)) if !x.iter().any(|s| y.contains(s)) => Some(false),
                (Null, Null) => Some(true),
                (Bool(x), Bool(y)) => Some(x == y),
                // Null against a string or number literal is a type error in most
                // languages; the answer is left open.
                _ => None,
            };
            equal.map_or(Unknown, |e| Bool(e == (op == OpKind::Eq)))
        }
        (OpKind::Lt | OpKind::Le | OpKind::Gt | OpKind::Ge, [Strings(x), Strings(y)])
            if x.len() == 1 && y.len() == 1 =>
        {
            Bool(compare(op, x[0].cmp(&y[0])))
        }
        (OpKind::And, [Bool(a), Bool(b)]) => Bool(*a && *b),
        (OpKind::Or, [Bool(a), Bool(b)]) => Bool(*a || *b),
        _ => Unknown,
    }
}

fn compare(op: OpKind, ordering: std::cmp::Ordering) -> bool {
    match op {
        OpKind::Lt => ordering.is_lt(),
        OpKind::Le => ordering.is_le(),
        OpKind::Gt => ordering.is_gt(),
        _ => ordering.is_ge(),
    }
}

/// Integer arithmetic on exact values. A result that does not fit in 64 bits is unknown,
/// since the width of the type is not known here.
fn integer(op: OpKind, a: i64, b: i64) -> Value {
    use Value::{Bool, Int, Unknown};
    let shift = u32::try_from(b).ok().filter(|&s| s < 63);
    let result = match op {
        OpKind::Add => a.checked_add(b),
        OpKind::Sub => a.checked_sub(b),
        OpKind::Mul => a.checked_mul(b),
        OpKind::Div => a.checked_div(b),
        OpKind::Rem => a.checked_rem(b),
        OpKind::And => Some(a & b),
        OpKind::Or => Some(a | b),
        OpKind::Xor => Some(a ^ b),
        OpKind::AndNot => Some(a & !b),
        OpKind::Shl => shift.and_then(|s| a.checked_shl(s)).filter(|r| r >> shift.unwrap_or(0) == a),
        OpKind::Shr => shift.map(|s| a >> s),
        OpKind::Eq => return Bool(a == b),
        OpKind::Ne => return Bool(a != b),
        OpKind::Lt | OpKind::Le | OpKind::Gt | OpKind::Ge => return Bool(compare(op, a.cmp(&b))),
        _ => None,
    };
    result.map_or(Unknown, Int)
}
