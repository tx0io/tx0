//! Building a body straight from syntax, in SSA form.
//!
//! A front end assigns source variables with [`Builder::write_var`] and reads them with
//! [`Builder::read_var`]. A read in a block that has assigned the variable gets that value
//! at once; any other read gets a value that stands for the variable on entry to the
//! block. [`Builder::finish`] then places block parameters at the iterated dominance
//! frontier of the blocks that assign each variable read that way, as Cytron et al.
//! describe in "Efficiently Computing Static Single Assignment Form and the Control
//! Dependence Graph" (TOPLAS 1991), and gives every read its definition in one walk over
//! the dominator tree. Parameters that receive a single value, and parameters that no
//! read needs, are removed, which leaves the same minimal form as the on-demand
//! construction of Braun et al. (CC 2013), at a cost linear in the size of the body and
//! its dominance frontiers rather than in variables times blocks. A block is *sealed*
//! once all jumps into it are known; jumping to a sealed block is a mistake of the front
//! end. [`Builder::finish`] also lets jumps to empty blocks go straight on, drops
//! unreachable blocks, and numbers blocks and values canonically.
//!
//! One builder can build many bodies: [`Builder::build`] finishes a body and
//! [`Builder::reset`] starts the next, keeping every buffer, so a front end that keeps one
//! builder per file allocates little beyond the bodies themselves. Symbols are interned
//! once for all bodies of a builder and numbered per body. Instructions are kept with
//! their lists of values in one pool, and the finished body is a few flat arrays.
//!
//! Walks use explicit stacks rather than recursion, so no input can exhaust the stack, and
//! a body larger than [`STEP_LIMIT`] is refused rather than built at any cost.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::mem::take;

use crate::body::{
    Block, BlockId, Body, BodyFlags, BodyKind, Call, Callee, Capture, Constant, Def, Edge, EdgeKind, FuncKey,
    Inst, List, OpKind, Param, ParamKind, Place, PlaceId, Pooled, Span, Staged, Sym, Symbols, Terminator,
    ValueId, ValueInfo,
};

/// A source variable, numbered by the front end.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Var(pub u32);

/// Why [`Builder::finish`] could not produce a body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuildError {
    /// A block reachable from the entry has no terminator.
    Unterminated(BlockId),
    /// The entry block is the target of a jump.
    EntryHasPredecessors,
    /// The body is larger than [`STEP_LIMIT`] allows.
    TooLarge,
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unterminated(block) => write!(f, "block {block} has no terminator"),
            Self::EntryHasPredecessors => f.write_str("the entry block is the target of a jump"),
            Self::TooLarge => f.write_str("the body is too large"),
        }
    }
}

impl std::error::Error for BuildError {}

/// How many values, blocks and steps of SSA construction one body may take. A front end
/// that sees [`Builder::exhausted`] stops lowering, and [`Builder::finish`] then fails with
/// [`BuildError::TooLarge`], so that no single function costs seconds or gigabytes. It is
/// far above the largest functions written by hand.
pub const STEP_LIMIT: usize = 1 << 21;

#[derive(Debug)]
struct ValueData {
    /// The block of a parameter.
    block: Option<BlockId>,
    span: Span,
    name: Option<Sym>,
    /// The value this one was found equal to, or itself.
    replaced: ValueId,
}

#[derive(Debug, Default)]
struct BlockData {
    params: Vec<ValueId>,
    /// Parameters before this index were declared by the front end, not by SSA
    /// construction, and are never removed.
    fixed: usize,
    insts: Vec<Inst<Staged>>,
    spans: Vec<Span>,
    term: Option<Terminator<Staged>>,
    term_span: Span,
    /// Distinct predecessors, in the order of their first edge into this block.
    preds: Vec<BlockId>,
    sealed: bool,
    /// Variables assigned in this block, each once, in the order of their first assignment.
    writes: Vec<Var>,
    /// Variables read in this block before any assignment in it, with the value that
    /// stands for the variable on entry until [`Builder::finish`] knows it.
    reads: Vec<(Var, ValueId)>,
    /// The variables that SSA construction gives parameters here, in order.
    param_vars: Vec<Var>,
    span: Span,
}

impl BlockData {
    /// Empties the block for reuse, keeping its buffers.
    fn clear(&mut self, span: Span) {
        self.params.clear();
        self.fixed = 0;
        self.insts.clear();
        self.spans.clear();
        self.term = None;
        self.term_span = span;
        self.preds.clear();
        self.sealed = false;
        self.writes.clear();
        self.reads.clear();
        self.param_vars.clear();
        self.span = span;
    }
}

/// The value of a variable in a block so far.
#[derive(Clone, Copy, Debug)]
struct Slot {
    value: ValueId,
    /// Whether the block assigns the variable, rather than only reading it on entry.
    written: bool,
}

/// The texts of all symbols a builder has seen, each stored once, and the numbering of
/// those the current body uses.
#[derive(Debug, Default)]
struct Interner {
    text: String,
    /// Where each interned text ends in `text`.
    ends: Vec<u32>,
    /// One more than the number of an interned text, or 0 for a free slot, found by the
    /// hash of the text and linear probing. Its length is a power of two and more than
    /// twice the number of texts.
    slots: Vec<u32>,
    /// For each interned text, the body symbol it has if `stamps` holds the current stamp.
    local: Vec<u32>,
    stamps: Vec<u32>,
    stamp: u32,
    /// The interned text of each symbol of the current body.
    body: Vec<u32>,
}

impl Interner {
    fn text_of(&self, id: u32) -> &str {
        let end = self.ends[id as usize] as usize;
        let start = if id == 0 { 0 } else { self.ends[id as usize - 1] as usize };
        &self.text[start..end]
    }

    /// The number of a text among all interned texts.
    fn id(&mut self, text: &str) -> u32 {
        if self.slots.len() <= 2 * self.ends.len() {
            let size = (self.slots.len() * 2).max(64);
            self.slots.clear();
            self.slots.resize(size, 0);
            let mask = size - 1;
            for id in 0..index_u32(self.ends.len()) {
                let mut slot = symbol_hash(self.text_of(id)) & mask;
                while self.slots[slot] != 0 {
                    slot = (slot + 1) & mask;
                }
                self.slots[slot] = id + 1;
            }
        }
        let mask = self.slots.len() - 1;
        let mut slot = symbol_hash(text) & mask;
        loop {
            match self.slots[slot] {
                0 => break,
                n if self.text_of(n - 1) == text => return n - 1,
                _ => slot = (slot + 1) & mask,
            }
        }
        self.text.push_str(text);
        self.ends.push(index_u32(self.text.len()));
        self.local.push(0);
        self.stamps.push(0);
        let id = index_u32(self.ends.len() - 1);
        self.slots[slot] = id + 1;
        id
    }

    fn intern(&mut self, text: &str) -> Sym {
        let id = self.id(text) as usize;
        if self.stamps[id] != self.stamp {
            self.stamps[id] = self.stamp;
            self.local[id] = index_u32(self.body.len());
            self.body.push(index_u32(id));
        }
        Sym(self.local[id])
    }

    fn get(&self, sym: Sym) -> &str {
        self.text_of(self.body[sym.index()])
    }

    /// Forgets the numbering of the current body.
    fn next_body(&mut self) {
        self.body.clear();
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.stamps.fill(0);
            self.stamp = 1;
        }
    }

    /// The symbol table of the current body.
    fn symbols(&self) -> Symbols {
        let bytes = self.body.iter().map(|&id| self.text_of(id).len()).sum();
        let mut symbols = Symbols::with_capacity(self.body.len(), bytes);
        for &id in &self.body {
            symbols.push(self.text_of(id));
        }
        symbols
    }
}

/// Buffers of [`Builder::finish`], kept between bodies.
#[derive(Debug, Default)]
struct Scratch {
    live: Vec<bool>,
    /// The values defined in reachable blocks.
    defined: Vec<bool>,
    rank: Vec<u32>,
    idom: Vec<BlockId>,
    global: Vec<bool>,
    first_read: Vec<u32>,
    by_first_read: Vec<u32>,
    placed_for: Vec<u32>,
    queued_for: Vec<u32>,
    work: Vec<BlockId>,
    frontier_start: Vec<u32>,
    frontier_entries: Vec<BlockId>,
    frontier_last: Vec<u32>,
    frontier_fill: Vec<u32>,
    def_start: Vec<u32>,
    def_blocks: Vec<BlockId>,
    def_fill: Vec<u32>,
    child_start: Vec<u32>,
    children: Vec<BlockId>,
    child_fill: Vec<u32>,
    current: Vec<ValueId>,
    undo: Vec<(Var, ValueId)>,
    stack: Vec<(BlockId, usize, u32)>,
    order: Vec<BlockId>,
    visited: Vec<bool>,
    dfs: Vec<(BlockId, usize)>,
    forward: Vec<Option<Edge<Staged>>>,
    needed: Vec<bool>,
    param_index: Vec<u32>,
    param_work: Vec<(BlockId, ValueId)>,
    mask: Vec<bool>,
    block_map: Vec<u32>,
    value_map: Vec<u32>,
    places: HashMap<Place, u32, Fast>,
}

/// Builds [`Body`]s, one at a time. See the [module documentation](self).
#[derive(Debug)]
pub struct Builder {
    func: FuncKey,
    kind: BodyKind,
    params: Vec<Param>,
    captures: Vec<Capture>,
    flags: BodyFlags,
    span: Span,
    symbols: Interner,
    /// The blocks of the current body are the first `block_count`; the others are kept
    /// for reuse.
    blocks: Vec<BlockData>,
    block_count: usize,
    /// The values of the lists of instructions and terminators.
    operands: Vec<ValueId>,
    values: Vec<ValueData>,
    defs: HashMap<(Var, BlockId), Slot, Fast>,
    var_names: Vec<Option<Sym>>,
    undef: Option<ValueId>,
    allocs: u32,
    calls: u32,
    /// A buffer for the arguments of a parameter, kept between calls.
    args: Vec<ValueId>,
    /// The values that stood for reads of variables on entry to reachable blocks.
    entry_reads: Vec<ValueId>,
    scratch: Scratch,
}

impl Builder {
    /// A builder with an empty, sealed entry block.
    #[must_use]
    pub fn new(func: FuncKey, kind: BodyKind, span: Span) -> Self {
        let mut builder = Self {
            func: FuncKey::default(),
            kind,
            params: Vec::new(),
            captures: Vec::new(),
            flags: BodyFlags::default(),
            span,
            symbols: Interner::default(),
            blocks: Vec::new(),
            block_count: 0,
            operands: Vec::new(),
            values: Vec::new(),
            defs: HashMap::default(),
            var_names: Vec::new(),
            undef: None,
            allocs: 0,
            calls: 0,
            args: Vec::new(),
            entry_reads: Vec::new(),
            scratch: Scratch::default(),
        };
        builder.reset(func, kind, span);
        builder
    }

    /// Starts a new body with an empty, sealed entry block, dropping what was built of the
    /// previous one and keeping the buffers and interned symbols.
    pub fn reset(&mut self, func: FuncKey, kind: BodyKind, span: Span) {
        self.func = func;
        self.kind = kind;
        self.params.clear();
        self.captures.clear();
        self.flags = BodyFlags::default();
        self.span = span;
        self.symbols.next_body();
        self.block_count = 0;
        self.operands.clear();
        self.values.clear();
        self.defs.clear();
        self.var_names.clear();
        self.undef = None;
        self.allocs = 0;
        self.calls = 0;
        self.entry_reads.clear();
        let entry = self.new_block(span);
        self.blocks[entry.index()].sealed = true;
    }

    #[must_use]
    pub fn entry(&self) -> BlockId {
        BlockId::ENTRY
    }

    pub fn intern(&mut self, text: &str) -> Sym {
        self.symbols.intern(text)
    }

    #[must_use]
    pub fn symbol(&self, sym: Sym) -> &str {
        self.symbols.get(sym)
    }

    /// How many values the builder has room for without allocating, which grows with
    /// the largest body it has built. A front end that keeps builders can drop those that
    /// grew large.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.values.capacity()
    }

    /// Makes room for about this many values and blocks, as a front end can estimate
    /// from the size of the source.
    pub fn reserve(&mut self, values: usize, blocks: usize) {
        self.values.reserve(values);
        self.blocks.reserve(blocks.saturating_sub(self.blocks.len() - self.block_count));
        self.defs.reserve(values);
    }

    pub fn set_flag(&mut self, flag: BodyFlags) {
        self.flags.insert(flag);
    }

    /// Whether the body has grown past [`STEP_LIMIT`]. A front end should stop adding to
    /// it; [`Builder::finish`] will fail.
    #[must_use]
    pub fn exhausted(&self) -> bool {
        self.values.len() + self.block_count > STEP_LIMIT
    }

    /// A new source variable with a name for dumps.
    pub fn new_var(&mut self, name: &str) -> Var {
        let sym = self.intern(name);
        self.var_names.push(Some(sym));
        Var(index_u32(self.var_names.len() - 1))
    }

    /// Adds a parameter of the body. Parameters come before captures.
    ///
    /// # Panics
    ///
    /// If a capture was added before.
    pub fn add_param(&mut self, name: &str, kind: ParamKind, span: Span) -> ValueId {
        assert!(self.captures.is_empty(), "parameters come before captures");
        let name = self.intern(name);
        self.params.push(Param { name, kind });
        self.entry_param(name, span)
    }

    pub fn add_capture(&mut self, name: &str, by_cell: bool, span: Span) -> ValueId {
        let name = self.intern(name);
        self.captures.push(Capture { name, by_cell });
        self.entry_param(name, span)
    }

    fn entry_param(&mut self, name: Sym, span: Span) -> ValueId {
        let value = self.new_value(Some(BlockId::ENTRY), span);
        self.values[value.index()].name = Some(name);
        let entry = &mut self.blocks[0];
        entry.params.push(value);
        entry.fixed = entry.params.len();
        value
    }

    /// A new block, not yet sealed.
    pub fn new_block(&mut self, span: Span) -> BlockId {
        if self.block_count == self.blocks.len() {
            self.blocks.push(BlockData::default());
        }
        self.blocks[self.block_count].clear(span);
        self.block_count += 1;
        BlockId(index_u32(self.block_count - 1))
    }

    /// A new block for the exceptional successors of calls, with the thrown value as its
    /// first parameter. Normal edges into it pass that value explicitly.
    pub fn new_handler_block(&mut self, span: Span) -> (BlockId, ValueId) {
        let block = self.new_block(span);
        let thrown = self.new_value(Some(block), span);
        let data = &mut self.blocks[block.index()];
        data.params.push(thrown);
        data.fixed = 1;
        self.flags.insert(BodyFlags::HAS_HANDLERS);
        (block, thrown)
    }

    #[must_use]
    pub fn is_terminated(&self, block: BlockId) -> bool {
        self.blocks[block.index()].term.is_some()
    }

    fn new_value(&mut self, block: Option<BlockId>, span: Span) -> ValueId {
        let id = ValueId(index_u32(self.values.len()));
        self.values.push(ValueData { block, span, name: None, replaced: id });
        id
    }

    /// A list of the operand pool with these values.
    fn list(&mut self, values: &[ValueId]) -> List {
        let start = index_u32(self.operands.len());
        self.operands.extend_from_slice(values);
        List { start, len: index_u32(values.len()) }
    }

    fn stage_call(&mut self, call: &Call) -> Call<Staged> {
        Call {
            dsts: self.list(&call.dsts),
            callee: call.callee,
            args: self.list(&call.args),
            site: call.site,
        }
    }

    /// The instruction with its lists moved into the operand pool.
    fn stage(&mut self, inst: Inst) -> Inst<Staged> {
        match inst {
            Inst::Const { dst, value } => Inst::Const { dst, value },
            Inst::Op { dst, op, args } => Inst::Op { dst, op, args: self.list(&args) },
            Inst::Alloc { dst, ty, site } => Inst::Alloc { dst, ty, site },
            Inst::Load { dst, place } => Inst::Load { dst, place },
            Inst::Store { place, value } => Inst::Store { place, value },
            Inst::MakeClosure { dst, func, captures } => {
                Inst::MakeClosure { dst, func, captures: self.list(&captures) }
            }
            Inst::Intrinsic { dst, name, args } => Inst::Intrinsic { dst, name, args: self.list(&args) },
            Inst::Havoc { reason } => Inst::Havoc { reason },
            Inst::Call(call) => Inst::Call(self.stage_call(&call)),
        }
    }

    fn stage_edge(&mut self, edge: &Edge) -> Edge<Staged> {
        Edge { block: edge.block, args: self.list(&edge.args) }
    }

    fn stage_term(&mut self, term: Terminator) -> Terminator<Staged> {
        match term {
            Terminator::Goto(edge) => Terminator::Goto(self.stage_edge(&edge)),
            Terminator::Branch { cond, then, else_ } => {
                Terminator::Branch { cond, then: self.stage_edge(&then), else_: self.stage_edge(&else_) }
            }
            Terminator::Switch { on, arms, default } => Terminator::Switch {
                on,
                arms: arms.into_iter().map(|(c, e)| (c, self.stage_edge(&e))).collect(),
                default: self.stage_edge(&default),
            },
            Terminator::Call { call, normal, unwind } => Terminator::Call {
                call: self.stage_call(&call),
                normal: self.stage_edge(&normal),
                unwind: unwind.map(|u| self.stage_edge(&u)),
            },
            Terminator::Return(values) => Terminator::Return(self.list(&values)),
            Terminator::Throw(value) => Terminator::Throw(value),
            Terminator::Unreachable => Terminator::Unreachable,
        }
    }

    fn push(&mut self, block: BlockId, inst: Inst<Staged>, span: Span) {
        let data = &mut self.blocks[block.index()];
        data.insts.push(inst);
        data.spans.push(span);
    }

    /// Appends an instruction that defines a value, built by `make` from the new value.
    pub fn define(&mut self, block: BlockId, span: Span, make: impl FnOnce(ValueId) -> Inst) -> ValueId {
        let dst = self.new_value(None, span);
        let inst = make(dst);
        debug_assert_eq!(inst.def(), Some(dst));
        let inst = self.stage(inst);
        self.push(block, inst, span);
        dst
    }

    /// Appends an instruction that defines no value.
    pub fn effect(&mut self, block: BlockId, inst: Inst, span: Span) {
        debug_assert!(inst.def().is_none());
        let inst = self.stage(inst);
        self.push(block, inst, span);
    }

    fn define_staged(
        &mut self,
        block: BlockId,
        span: Span,
        make: impl FnOnce(ValueId) -> Inst<Staged>,
    ) -> ValueId {
        let dst = self.new_value(None, span);
        let inst = make(dst);
        self.push(block, inst, span);
        dst
    }

    pub fn constant(&mut self, block: BlockId, value: Constant, span: Span) -> ValueId {
        self.define_staged(block, span, |dst| Inst::Const { dst, value })
    }

    // Front ends written against this signature pass a vector; `op_with` borrows.
    #[allow(clippy::needless_pass_by_value)]
    pub fn op(&mut self, block: BlockId, op: OpKind, args: Vec<ValueId>, span: Span) -> ValueId {
        self.op_with(block, op, &args, span)
    }

    /// Like [`Builder::op`], with the arguments borrowed.
    pub fn op_with(&mut self, block: BlockId, op: OpKind, args: &[ValueId], span: Span) -> ValueId {
        let args = self.list(args);
        self.define_staged(block, span, |dst| Inst::Op { dst, op, args })
    }

    pub fn load(&mut self, block: BlockId, place: Place, span: Span) -> ValueId {
        self.define_staged(block, span, |dst| Inst::Load { dst, place })
    }

    pub fn store(&mut self, block: BlockId, place: Place, value: ValueId, span: Span) {
        self.push(block, Inst::Store { place, value }, span);
    }

    /// A fresh object; allocation sites are numbered in the order of these calls.
    pub fn alloc(&mut self, block: BlockId, ty: Option<Sym>, span: Span) -> ValueId {
        let site = self.allocs;
        self.allocs += 1;
        self.define_staged(block, span, |dst| Inst::Alloc { dst, ty, site })
    }

    // Front ends written against this signature pass a vector; `intrinsic_with` borrows.
    #[allow(clippy::needless_pass_by_value)]
    pub fn intrinsic(&mut self, block: BlockId, name: &str, args: Vec<ValueId>, span: Span) -> ValueId {
        self.intrinsic_with(block, name, &args, span)
    }

    /// Like [`Builder::intrinsic`], with the arguments borrowed.
    pub fn intrinsic_with(&mut self, block: BlockId, name: &str, args: &[ValueId], span: Span) -> ValueId {
        let name = self.intern(name);
        let args = self.list(args);
        self.define_staged(block, span, |dst| Inst::Intrinsic { dst: Some(dst), name, args })
    }

    /// An intrinsic that defines no value, such as a send on a channel.
    pub fn intrinsic_effect(&mut self, block: BlockId, name: &str, args: &[ValueId], span: Span) {
        let name = self.intern(name);
        let args = self.list(args);
        self.push(block, Inst::Intrinsic { dst: None, name, args }, span);
    }

    /// A closure of the body `func` with the values of its captures.
    pub fn make_closure(&mut self, block: BlockId, func: Sym, captures: &[ValueId], span: Span) -> ValueId {
        let captures = self.list(captures);
        self.define_staged(block, span, |dst| Inst::MakeClosure { dst, func, captures })
    }

    /// Ends a block. The arguments of each edge are those of the target's parameters
    /// that the front end declared; SSA construction adds the others.
    ///
    /// # Panics
    ///
    /// If the block already has a terminator, or an edge goes to a sealed block.
    pub fn terminate(&mut self, block: BlockId, term: Terminator, span: Span) {
        let term = self.stage_term(term);
        self.terminate_staged(block, term, span);
    }

    /// Ends a block with a return of these values.
    pub fn terminate_return(&mut self, block: BlockId, values: &[ValueId], span: Span) {
        let values = self.list(values);
        self.terminate_staged(block, Terminator::Return(values), span);
    }

    fn terminate_staged(&mut self, block: BlockId, term: Terminator<Staged>, span: Span) {
        assert!(self.blocks[block.index()].term.is_none(), "block {block} is terminated twice");
        for succ in term.successors() {
            let target = &mut self.blocks[succ.index()];
            assert!(!target.sealed, "jump from {block} to sealed block {succ}");
            if !target.preds.contains(&block) {
                target.preds.push(block);
            }
        }
        self.blocks[block.index()].term = Some(term);
        self.blocks[block.index()].term_span = span;
    }

    /// A call, and the block where code continues with its results. With a handler to
    /// unwind to, the call ends `block` and code continues in a new, sealed block;
    /// without one, the call is an instruction of `block`.
    // Front ends written against this signature pass a vector; `call_with` borrows.
    #[allow(clippy::needless_pass_by_value)]
    pub fn call(
        &mut self,
        block: BlockId,
        callee: Callee,
        args: Vec<ValueId>,
        results: usize,
        unwind: Option<Edge>,
        span: Span,
    ) -> (BlockId, Vec<ValueId>) {
        let unwind = unwind.map(|u| self.stage_edge(&u));
        let (next, dsts) = self.call_staged(block, callee, &args, results, unwind, span);
        (next, self.operands[dsts.range()].to_vec())
    }

    /// Like [`Builder::call`], with the arguments borrowed, a handler block to unwind to
    /// that takes no arguments besides the thrown value, and the results as consecutive
    /// values: `results.start` up to `results.end`.
    pub fn call_with(
        &mut self,
        block: BlockId,
        callee: Callee,
        args: &[ValueId],
        results: usize,
        unwind: Option<BlockId>,
        span: Span,
    ) -> (BlockId, std::ops::Range<u32>) {
        let first = index_u32(self.values.len());
        let unwind = unwind.map(Edge::to);
        let (next, _) = self.call_staged(block, callee, args, results, unwind, span);
        (next, first..first + index_u32(results))
    }

    fn call_staged(
        &mut self,
        block: BlockId,
        callee: Callee,
        args: &[ValueId],
        results: usize,
        unwind: Option<Edge<Staged>>,
        span: Span,
    ) -> (BlockId, List) {
        let start = index_u32(self.operands.len());
        for _ in 0..results {
            let dst = self.new_value(None, span);
            self.operands.push(dst);
        }
        let dsts = List { start, len: index_u32(results) };
        let site = self.calls;
        self.calls += 1;
        let args = self.list(args);
        let call = Call { dsts, callee, args, site };
        let Some(unwind) = unwind else {
            self.push(block, Inst::Call(call), span);
            return (block, dsts);
        };
        let normal = self.new_block(span);
        self.terminate_staged(
            block,
            Terminator::Call { call, normal: Edge::to(normal), unwind: Some(unwind) },
            span,
        );
        self.seal(normal);
        (normal, dsts)
    }

    pub fn write_var(&mut self, var: Var, block: BlockId, value: ValueId) {
        let data = &mut self.values[value.index()];
        if data.name.is_none() {
            data.name = self.var_names.get(var.0 as usize).copied().flatten();
        }
        let slot = Slot { value, written: true };
        if !self.defs.insert((var, block), slot).is_some_and(|old| old.written) {
            self.blocks[block.index()].writes.push(var);
        }
    }

    /// The value of a variable at the end of what has been built of `block`.
    ///
    /// When the block has not assigned the variable, the value stands for the variable on
    /// entry to the block, which [`Builder::finish`] determines once all blocks are known.
    pub fn read_var(&mut self, var: Var, block: BlockId) -> ValueId {
        if let Some(slot) = self.defs.get(&(var, block)) {
            return slot.value;
        }
        let value = self.new_value(None, Span::default());
        self.blocks[block.index()].reads.push((var, value));
        self.defs.insert((var, block), Slot { value, written: false });
        value
    }

    fn undef(&mut self) -> ValueId {
        if let Some(undef) = self.undef {
            return undef;
        }
        let undef = self.new_value(None, Span::default());
        self.undef = Some(undef);
        undef
    }

    /// Marks a block as having all its predecessors: no more jumps may go to it.
    pub fn seal(&mut self, block: BlockId) {
        self.blocks[block.index()].sealed = true;
    }

    fn resolve(&mut self, value: ValueId) -> ValueId {
        resolve(&mut self.values, value)
    }

    /// The position of a parameter in its block's edge arguments, by edge kind.
    fn arg_index(index: usize, kind: EdgeKind) -> Option<usize> {
        match kind {
            EdgeKind::Normal => Some(index),
            EdgeKind::Unwind => index.checked_sub(1),
        }
    }

    /// Drops unreachable blocks, places block parameters where definitions of variables
    /// meet, removes those that receive a single value or that no read needs, and numbers
    /// blocks in reverse postorder and values in the order of their definitions.
    ///
    /// # Errors
    ///
    /// If a reachable block has no terminator, the entry block is a jump target, or the
    /// body is larger than [`STEP_LIMIT`] allows.
    pub fn finish(mut self) -> Result<Body, BuildError> {
        self.build()
    }

    /// Like [`Builder::finish`], but keeps the builder for the next body, which
    /// [`Builder::reset`] starts.
    ///
    /// # Errors
    ///
    /// As [`Builder::finish`].
    pub fn build(&mut self) -> Result<Body, BuildError> {
        if !self.blocks[0].preds.is_empty() {
            return Err(BuildError::EntryHasPredecessors);
        }
        if self.exhausted() {
            return Err(BuildError::TooLarge);
        }
        let mut order = take(&mut self.scratch.order);
        let result = self.build_in(&mut order);
        self.scratch.order = order;
        result
    }

    fn build_in(&mut self, order: &mut Vec<BlockId>) -> Result<Body, BuildError> {
        self.reverse_postorder(order)?;
        self.mark_live(order);
        let placed = self.construct_ssa(order)?;
        if placed {
            self.remove_trivial_params(order);
            self.remove_unneeded_params(order);
        }
        self.thread_jumps(order);
        self.reverse_postorder(order)?;
        self.mark_live(order);
        Ok(self.renumber(order))
    }

    fn mark_live(&mut self, order: &[BlockId]) {
        let live = &mut self.scratch.live;
        live.clear();
        live.resize(self.block_count, false);
        for &b in order {
            live[b.index()] = true;
        }
    }

    /// Replaces each read of a variable on entry to a block by the definition that reaches
    /// it, with parameters at the iterated dominance frontier of the blocks that assign
    /// the variable, as Cytron et al. describe in "Efficiently Computing Static Single
    /// Assignment Form and the Control Dependence Graph" (1991). Only variables read on
    /// entry to some reachable block get parameters, and renaming is one walk over the
    /// dominator tree, so the cost is linear in the size of the body and the dominance
    /// frontiers. Returns whether any parameter was placed.
    fn construct_ssa(&mut self, order: &[BlockId]) -> Result<bool, BuildError> {
        let vars = self.var_names.len();
        // Reads in unreachable blocks see nothing.
        let mut global = take(&mut self.scratch.global);
        global.clear();
        global.resize(vars, false);
        // The first read of each variable, which orders parameters as reads first needed
        // them.
        let mut first_read = take(&mut self.scratch.first_read);
        first_read.clear();
        first_read.resize(vars, u32::MAX);
        let mut any = false;
        for i in 0..self.block_count {
            if self.scratch.live[i] {
                for &(var, value) in &self.blocks[i].reads {
                    global[var.0 as usize] = true;
                    first_read[var.0 as usize] = first_read[var.0 as usize].min(value.0);
                    any = true;
                }
            } else if !self.blocks[i].reads.is_empty() {
                let undef = self.undef();
                for &(_, value) in &self.blocks[i].reads {
                    self.values[value.index()].replaced = undef;
                }
                self.blocks[i].reads.clear();
            }
        }
        let result = if any { self.place_params(order, &global, &first_read) } else { Ok(false) };
        self.scratch.global = global;
        self.scratch.first_read = first_read;
        result
    }

    fn place_params(
        &mut self,
        order: &[BlockId],
        global: &[bool],
        first_read: &[u32],
    ) -> Result<bool, BuildError> {
        let n = self.block_count;
        let mut rank = take(&mut self.scratch.rank);
        rank.clear();
        rank.resize(n, u32::MAX);
        for (i, &b) in order.iter().enumerate() {
            rank[b.index()] = index_u32(i);
        }
        self.dominators(order, &rank);
        let frontiers = self.frontiers(order);
        self.scratch.rank = rank;
        frontiers?;
        self.def_blocks(order, global);
        // Parameters at the iterated dominance frontier, variable by variable in the order
        // of their first reads, which is the order of the parameters in each block.
        let vars = global.len();
        let mut by_first_read = take(&mut self.scratch.by_first_read);
        by_first_read.clear();
        by_first_read.extend((0..index_u32(vars)).filter(|&v| global[v as usize]));
        by_first_read.sort_unstable_by_key(|&v| first_read[v as usize]);
        let s = &mut self.scratch;
        s.placed_for.clear();
        s.placed_for.resize(n, u32::MAX);
        s.queued_for.clear();
        s.queued_for.resize(n, u32::MAX);
        s.work.clear();
        let mut steps = 0usize;
        let mut failed = false;
        for &v in &by_first_read {
            let v = v as usize;
            let defs = &s.def_blocks[s.def_start[v] as usize..s.def_start[v + 1] as usize];
            if defs.is_empty() {
                continue;
            }
            let stamp = index_u32(v);
            for &b in defs {
                s.queued_for[b.index()] = stamp;
                s.work.push(b);
            }
            while let Some(x) = s.work.pop() {
                let frontier = &s.frontier_entries
                    [s.frontier_start[x.index()] as usize..s.frontier_start[x.index() + 1] as usize];
                for &y in frontier {
                    steps += 1;
                    if s.placed_for[y.index()] == stamp {
                        continue;
                    }
                    s.placed_for[y.index()] = stamp;
                    self.blocks[y.index()].param_vars.push(Var(stamp));
                    if s.queued_for[y.index()] != stamp {
                        s.queued_for[y.index()] = stamp;
                        s.work.push(y);
                    }
                }
            }
            if steps > STEP_LIMIT {
                failed = true;
                break;
            }
        }
        self.scratch.by_first_read = by_first_read;
        if failed {
            return Err(BuildError::TooLarge);
        }
        let mut placed = false;
        for &b in order {
            let span = self.blocks[b.index()].span;
            for i in 0..self.blocks[b.index()].param_vars.len() {
                let var = self.blocks[b.index()].param_vars[i];
                let param = self.new_value(Some(b), span);
                self.values[param.index()].name = self.var_names.get(var.0 as usize).copied().flatten();
                self.blocks[b.index()].params.push(param);
                placed = true;
            }
        }
        if self.exhausted() {
            return Err(BuildError::TooLarge);
        }
        self.rename(order, global);
        Ok(placed)
    }

    /// The reachable blocks assigning each variable in `global`, grouped by variable, in
    /// reverse postorder within each group: variable `v` has
    /// `def_blocks[def_start[v] as usize..def_start[v + 1] as usize]`.
    fn def_blocks(&mut self, order: &[BlockId], global: &[bool]) {
        let vars = global.len();
        let s = &mut self.scratch;
        s.def_start.clear();
        s.def_start.resize(vars + 1, 0);
        for &b in order {
            for var in &self.blocks[b.index()].writes {
                if global[var.0 as usize] {
                    s.def_start[var.0 as usize + 1] += 1;
                }
            }
        }
        for i in 0..vars {
            s.def_start[i + 1] += s.def_start[i];
        }
        s.def_blocks.clear();
        s.def_blocks.resize(s.def_start[vars] as usize, BlockId(0));
        s.def_fill.clear();
        s.def_fill.extend_from_slice(&s.def_start);
        for &b in order {
            for var in &self.blocks[b.index()].writes {
                if global[var.0 as usize] {
                    s.def_blocks[s.def_fill[var.0 as usize] as usize] = b;
                    s.def_fill[var.0 as usize] += 1;
                }
            }
        }
    }

    /// The immediate dominator of each reachable block, into `scratch.idom`, by the
    /// algorithm of Cooper, Harvey and Kennedy; the entry's is itself.
    fn dominators(&mut self, order: &[BlockId], rank: &[u32]) {
        const NONE: BlockId = BlockId(u32::MAX);
        let live = &self.scratch.live;
        let idom = &mut self.scratch.idom;
        idom.clear();
        idom.resize(self.block_count, NONE);
        idom[0] = BlockId::ENTRY;
        let mut changed = true;
        while changed {
            changed = false;
            for &b in order.iter().skip(1) {
                let mut new = NONE;
                for &p in &self.blocks[b.index()].preds {
                    if !live[p.index()] || idom[p.index()] == NONE {
                        continue;
                    }
                    new = if new == NONE { p } else { intersect(idom, rank, p, new) };
                }
                if idom[b.index()] != new {
                    idom[b.index()] = new;
                    changed = true;
                }
            }
        }
    }

    /// The dominance frontier of each reachable block, into `scratch.frontier_start` and
    /// `scratch.frontier_entries`.
    fn frontiers(&mut self, order: &[BlockId]) -> Result<(), BuildError> {
        let n = self.block_count;
        let s = &mut self.scratch;
        s.frontier_start.clear();
        s.frontier_start.resize(n + 1, 0);
        s.frontier_last.clear();
        s.frontier_last.resize(n, u32::MAX);
        let mut total = 0usize;
        // Counts first, then fills, walking up from each predecessor of a join to the
        // join's immediate dominator.
        for pass in 0..2 {
            if pass == 1 {
                s.frontier_fill.clear();
                s.frontier_fill.extend_from_slice(&s.frontier_start);
                s.frontier_entries.clear();
                s.frontier_entries.resize(total, BlockId(0));
            }
            s.frontier_last.fill(u32::MAX);
            for &b in order {
                let preds = &self.blocks[b.index()].preds;
                if preds.iter().filter(|p| s.live[p.index()]).take(2).count() < 2 {
                    continue;
                }
                for &p in preds {
                    if !s.live[p.index()] {
                        continue;
                    }
                    let mut runner = p;
                    while runner != s.idom[b.index()] {
                        if s.frontier_last[runner.index()] != b.0 {
                            s.frontier_last[runner.index()] = b.0;
                            if pass == 0 {
                                s.frontier_start[runner.index() + 1] += 1;
                                total += 1;
                                if total > STEP_LIMIT {
                                    return Err(BuildError::TooLarge);
                                }
                            } else {
                                s.frontier_entries[s.frontier_fill[runner.index()] as usize] = b;
                                s.frontier_fill[runner.index()] += 1;
                            }
                        }
                        runner = s.idom[runner.index()];
                    }
                }
            }
            if pass == 0 {
                for i in 0..n {
                    s.frontier_start[i + 1] += s.frontier_start[i];
                }
            }
        }
        Ok(())
    }

    /// Gives each read on entry to a block, and each parameter on each edge, the
    /// definition that reaches it, walking the dominator tree with the current definition
    /// of every variable.
    fn rename(&mut self, order: &[BlockId], global: &[bool]) {
        const NONE: ValueId = ValueId(u32::MAX);
        let n = self.block_count;
        let mut s = take(&mut self.scratch);
        // Children in the dominator tree, in reverse postorder.
        s.child_start.clear();
        s.child_start.resize(n + 1, 0);
        for &b in order.iter().skip(1) {
            s.child_start[s.idom[b.index()].index() + 1] += 1;
        }
        for i in 0..n {
            s.child_start[i + 1] += s.child_start[i];
        }
        s.children.clear();
        s.children.resize(order.len().saturating_sub(1), BlockId(0));
        s.child_fill.clear();
        s.child_fill.extend_from_slice(&s.child_start);
        for &b in order.iter().skip(1) {
            let parent = s.idom[b.index()].index();
            s.children[s.child_fill[parent] as usize] = b;
            s.child_fill[parent] += 1;
        }

        let undef = self.undef();
        s.current.clear();
        s.current.resize(global.len(), NONE);
        // Definitions replaced on the way down, restored on the way up.
        s.undo.clear();
        // Each entry is a block, the length of `undo` before it, and its next child.
        s.stack.clear();
        let mut enter = Some(BlockId::ENTRY);
        loop {
            if let Some(b) = enter.take() {
                let mark = s.undo.len();
                let fixed = self.blocks[b.index()].fixed;
                for i in 0..self.blocks[b.index()].param_vars.len() {
                    let var = self.blocks[b.index()].param_vars[i];
                    let param = self.blocks[b.index()].params[fixed + i];
                    s.undo.push((var, s.current[var.0 as usize]));
                    s.current[var.0 as usize] = param;
                }
                let reads = take(&mut self.blocks[b.index()].reads);
                for &(var, value) in &reads {
                    let mut found = s.current[var.0 as usize];
                    if found == NONE || self.resolve(found) == value {
                        found = undef;
                    }
                    self.values[value.index()].replaced = found;
                    self.entry_reads.push(value);
                }
                self.blocks[b.index()].reads = reads;
                self.blocks[b.index()].reads.clear();
                for i in 0..self.blocks[b.index()].writes.len() {
                    let var = self.blocks[b.index()].writes[i];
                    if global[var.0 as usize] {
                        let value = self.defs[&(var, b)].value;
                        s.undo.push((var, s.current[var.0 as usize]));
                        s.current[var.0 as usize] = value;
                    }
                }
                if let Some(mut term) = self.blocks[b.index()].term.take() {
                    let (blocks, operands, current) = (&self.blocks, &mut self.operands, &s.current);
                    term.for_each_edge_mut(|edge, _| {
                        let vars = &blocks[edge.block.index()].param_vars;
                        if vars.is_empty() {
                            return;
                        }
                        // The edge's arguments move to the end of the pool, followed by
                        // those of the new parameters.
                        let start = index_u32(operands.len());
                        operands.extend_from_within(edge.args.range());
                        for &var in vars {
                            let value = current[var.0 as usize];
                            operands.push(if value == NONE { undef } else { value });
                        }
                        edge.args = List { start, len: index_u32(operands.len()) - start };
                    });
                    self.blocks[b.index()].term = Some(term);
                }
                s.stack.push((b, mark, s.child_start[b.index()]));
            }
            let Some(top) = s.stack.last_mut() else { break };
            let (b, mark, next) = *top;
            if next < s.child_start[b.index() + 1] {
                top.2 += 1;
                enter = Some(s.children[next as usize]);
                continue;
            }
            s.stack.pop();
            while s.undo.len() > mark {
                let (var, old) = s.undo.pop().unwrap_or((Var(0), NONE));
                s.current[var.0 as usize] = old;
            }
        }
        self.scratch = s;
    }

    /// Lets jumps to a block that only jumps on go straight to its target. The normal
    /// edges of calls are left alone, so that call results keep a block of their own.
    fn thread_jumps(&mut self, order: &[BlockId]) {
        let mut forward = take(&mut self.scratch.forward);
        forward.clear();
        forward.extend(self.blocks[..self.block_count].iter().enumerate().map(
            |(i, data)| match &data.term {
                Some(Terminator::Goto(edge))
                    if i != 0
                        && data.params.is_empty()
                        && data.insts.is_empty()
                        && edge.block.index() != i =>
                {
                    Some(edge.clone())
                }
                _ => None,
            },
        ));
        if forward.iter().any(Option::is_some) {
            let resolve = |mut edge: Edge<Staged>| {
                // A cycle of empty blocks is left as it is after as many steps as there
                // are blocks.
                for _ in 0..forward.len() {
                    match &forward[edge.block.index()] {
                        Some(next) if edge.args.is_empty() => edge = next.clone(),
                        _ => break,
                    }
                }
                edge
            };
            for &block in order {
                let Some(term) = self.blocks[block.index()].term.as_mut() else { continue };
                if matches!(term, Terminator::Call { .. }) {
                    continue;
                }
                term.for_each_edge_mut(|edge, _| {
                    if forward[edge.block.index()].is_some() {
                        *edge = resolve(edge.clone());
                    }
                });
            }
        }
        self.scratch.forward = forward;
    }

    /// The blocks reachable from the entry in reverse postorder, into `order`.
    fn reverse_postorder(&mut self, order: &mut Vec<BlockId>) -> Result<(), BuildError> {
        let s = &mut self.scratch;
        s.visited.clear();
        s.visited.resize(self.block_count, false);
        order.clear();
        // Each entry is a block and the position of its next successor to visit.
        s.dfs.clear();
        s.dfs.push((BlockId::ENTRY, 0));
        s.visited[0] = true;
        while let Some(&mut (block, ref mut next)) = s.dfs.last_mut() {
            let term = self.blocks[block.index()].term.as_ref().ok_or(BuildError::Unterminated(block))?;
            if let Some(succ) = term.successors().nth(*next) {
                *next += 1;
                if !s.visited[succ.index()] {
                    s.visited[succ.index()] = true;
                    s.dfs.push((succ, 0));
                }
            } else {
                order.push(block);
                s.dfs.pop();
            }
        }
        order.reverse();
        Ok(())
    }

    /// The arguments that parameter `index` of `block` receives over edges from live
    /// predecessors, into `self.args`, or false if an edge lacks one.
    fn collect_args(&mut self, block: BlockId, index: usize) -> bool {
        let mut args = take(&mut self.args);
        args.clear();
        let mut complete = true;
        for &pred in &self.blocks[block.index()].preds {
            if !self.scratch.live[pred.index()] {
                continue;
            }
            let Some(term) = &self.blocks[pred.index()].term else { continue };
            for (edge, kind) in term.edges() {
                if edge.block == block {
                    match Self::arg_index(index, kind).filter(|&at| at < edge.args.len()) {
                        Some(at) => args.push(self.operands[edge.args.start as usize + at]),
                        None => complete = false,
                    }
                }
            }
        }
        self.args = args;
        complete
    }

    /// Marks parameters that receive only one value besides themselves as replaced by
    /// that value, until none is left, then removes them.
    fn remove_trivial_params(&mut self, order: &[BlockId]) {
        let mut removed = false;
        loop {
            let mut changed = false;
            for &block in order {
                let (fixed, count) = {
                    let data = &self.blocks[block.index()];
                    (data.fixed, data.params.len())
                };
                for index in fixed..count {
                    let param = self.blocks[block.index()].params[index];
                    if self.values[param.index()].replaced != param {
                        continue;
                    }
                    if !self.collect_args(block, index) {
                        continue;
                    }
                    let mut same = None;
                    let mut trivial = true;
                    for i in 0..self.args.len() {
                        let arg = self.resolve(self.args[i]);
                        if arg == param || Some(arg) == same {
                            continue;
                        }
                        if same.is_some() {
                            trivial = false;
                            break;
                        }
                        same = Some(arg);
                    }
                    if trivial {
                        let same = same.unwrap_or_else(|| self.undef());
                        self.values[param.index()].replaced = same;
                        changed = true;
                        removed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        if removed {
            self.drop_params(order, |builder, param| builder.values[param.index()].replaced == param);
        }
    }

    /// Removes the parameters that no read of a variable needs, directly or through the
    /// arguments of parameters that are needed.
    fn remove_unneeded_params(&mut self, order: &[BlockId]) {
        let mut needed = take(&mut self.scratch.needed);
        needed.clear();
        needed.resize(self.values.len(), false);
        let mut param_index = take(&mut self.scratch.param_index);
        param_index.clear();
        param_index.resize(self.values.len(), u32::MAX);
        let mut work = take(&mut self.scratch.param_work);
        work.clear();
        // The reads of variables, resolved to their definitions, need what they resolve to,
        // whether an instruction uses them or not, as they did when they were made.
        for i in 0..self.entry_reads.len() {
            let root = self.resolve(self.entry_reads[i]);
            needed[root.index()] = true;
        }
        for &block in order {
            let data = &self.blocks[block.index()];
            for (index, &param) in data.params.iter().enumerate().skip(data.fixed) {
                param_index[param.index()] = index_u32(index);
                if needed[param.index()] {
                    work.push((block, param));
                }
            }
        }
        while let Some((block, param)) = work.pop() {
            let index = param_index[param.index()] as usize;
            if !self.collect_args(block, index) {
                continue;
            }
            for i in 0..self.args.len() {
                let arg = self.resolve(self.args[i]);
                if !needed[arg.index()] {
                    needed[arg.index()] = true;
                    if param_index[arg.index()] != u32::MAX
                        && let Some(b) = self.values[arg.index()].block
                    {
                        work.push((b, arg));
                    }
                }
            }
        }
        self.drop_params(order, |_, param| needed[param.index()]);
        self.scratch.needed = needed;
        self.scratch.param_index = param_index;
        self.scratch.param_work = work;
    }

    /// Keeps the parameters added by SSA construction for which `keep` holds, and the
    /// matching arguments of edges from live predecessors.
    fn drop_params(&mut self, order: &[BlockId], keep: impl Fn(&mut Self, ValueId) -> bool) {
        let mut mask = take(&mut self.scratch.mask);
        for &block in order {
            let fixed = self.blocks[block.index()].fixed;
            mask.clear();
            let mut all = true;
            for index in 0..self.blocks[block.index()].params.len() {
                let param = self.blocks[block.index()].params[index];
                let kept = index < fixed || keep(self, param);
                all &= kept;
                mask.push(kept);
            }
            if all {
                continue;
            }
            let mut index = 0;
            self.blocks[block.index()].params.retain(|_| {
                index += 1;
                mask[index - 1]
            });
            for p in 0..self.blocks[block.index()].preds.len() {
                let pred = self.blocks[block.index()].preds[p];
                if !self.scratch.live[pred.index()] {
                    continue;
                }
                let operands = &mut self.operands;
                let Some(term) = self.blocks[pred.index()].term.as_mut() else { continue };
                term.for_each_edge_mut(|edge, kind| {
                    if edge.block != block {
                        return;
                    }
                    let offset = usize::from(kind == EdgeKind::Unwind);
                    let args = &mut operands[edge.args.range()];
                    let mut kept = 0;
                    for at in 0..args.len() {
                        if mask.get(at + offset).copied().unwrap_or(true) {
                            args[kept] = args[at];
                            kept += 1;
                        }
                    }
                    edge.args.len = index_u32(kept);
                });
            }
        }
        self.scratch.mask = mask;
    }

    /// Replaces every operand of the reachable blocks by what stands for it, and tells
    /// whether the undefined value is among them.
    fn resolve_operands(&mut self, order: &[BlockId]) -> bool {
        let mut undef_used = false;
        let undef = self.undef();
        // A value whose definition is in an unreachable block, such as the iterator of a
        // loop that a `goto` jumps into, reads as undefined where reachable code uses it.
        let mut defined = take(&mut self.scratch.defined);
        defined.clear();
        defined.resize(self.values.len(), false);
        defined[undef.index()] = true;
        for &b in order {
            let data = &self.blocks[b.index()];
            for &param in &data.params {
                defined[param.index()] = true;
            }
            for inst in &data.insts {
                for &dst in inst.defs_in(&self.operands) {
                    defined[dst.index()] = true;
                }
            }
            if let Some(Terminator::Call { call, .. }) = &data.term {
                for &dst in &self.operands[call.dsts.range()] {
                    defined[dst.index()] = true;
                }
            }
        }
        let values = &mut self.values;
        let operands = &mut self.operands;
        let mut fix = |v: &mut ValueId| {
            *v = resolve(values, *v);
            if !defined[v.index()] {
                *v = undef;
            }
            undef_used |= *v == undef;
        };
        for &old in order {
            let data = &mut self.blocks[old.index()];
            for inst in &mut data.insts {
                staged_uses_mut(inst, operands, &mut fix);
            }
            let Some(term) = data.term.as_mut() else { continue };
            staged_term_uses_mut(term, operands, &mut fix);
            term.for_each_edge_mut(|edge, _| operands[edge.args.range()].iter_mut().for_each(&mut fix));
        }
        self.scratch.defined = defined;
        undef_used
    }

    /// The finished body: blocks in `order`, values numbered in the order of their
    /// definitions, and lists, places and symbols in flat tables.
    fn renumber(&mut self, order: &[BlockId]) -> Body {
        let undef_used = self.resolve_operands(order);
        let undef = self.undef.filter(|_| undef_used);
        let mut s = take(&mut self.scratch);
        s.block_map.clear();
        s.block_map.resize(self.block_count, u32::MAX);
        for (new, &old) in order.iter().enumerate() {
            s.block_map[old.index()] = index_u32(new);
        }
        // Values are numbered first, block by block, so that the instructions can be
        // written with their final operands in one pass.
        let (values, operand_count, inst_count) = self.number_values(order, undef, &mut s.value_map);
        let mut out = Out {
            operands: Vec::with_capacity(operand_count),
            places: Vec::new(),
            value_map: &s.value_map,
            block_map: &s.block_map,
            place_ids: &mut s.places,
            pool: &self.operands,
        };
        out.place_ids.clear();
        let mut insts = Vec::with_capacity(inst_count);
        let mut spans = Vec::with_capacity(inst_count);
        let mut blocks = Vec::with_capacity(order.len());
        for (new, &old) in order.iter().enumerate() {
            let data = &mut self.blocks[old.index()];
            let params = out.map_list(&data.params);
            let first = index_u32(insts.len());
            if new == 0
                && let Some(undef) = undef
            {
                insts.push(Inst::Const { dst: out.value(undef), value: Constant::Undef });
                spans.push(Span::default());
            }
            for inst in data.insts.drain(..) {
                insts.push(out.inst(inst));
            }
            spans.extend_from_slice(&data.spans);
            let term = data.term.take().expect("reachable blocks are terminated");
            let term = out.term(term);
            blocks.push(Block {
                params,
                first,
                len: index_u32(insts.len()) - first,
                term,
                term_span: data.term_span,
                span: data.span,
            });
        }
        let (operands, places) = (out.operands, out.places);
        self.scratch = s;
        Body {
            func: take(&mut self.func),
            kind: self.kind,
            params: take(&mut self.params),
            captures: take(&mut self.captures),
            blocks,
            insts,
            spans,
            operands,
            places,
            values,
            symbols: self.symbols.symbols(),
            flags: self.flags,
            span: self.span,
        }
    }

    /// Numbers the values of the blocks in `order` in the order of their definitions,
    /// with `undef` first after the parameters of the entry if it is used, into
    /// `value_map`. Returns the values, and how many operands and instructions the body
    /// will have.
    fn number_values(
        &self,
        order: &[BlockId],
        undef: Option<ValueId>,
        value_map: &mut Vec<u32>,
    ) -> (Vec<ValueInfo>, usize, usize) {
        value_map.clear();
        value_map.resize(self.values.len(), u32::MAX);
        let mut values: Vec<ValueInfo> = Vec::with_capacity(self.values.len());
        let mut operand_count = 0;
        let mut inst_count = 0;
        for (new, &old) in order.iter().enumerate() {
            let id = BlockId(index_u32(new));
            let data = &self.blocks[old.index()];
            let mut number = |old: ValueId, def: Def| {
                value_map[old.index()] = index_u32(values.len());
                let d = &self.values[old.index()];
                values.push(ValueInfo { def, span: d.span, name: d.name });
            };
            for (index, &param) in data.params.iter().enumerate() {
                number(param, Def::Param { block: id, index: index_u32(index) });
            }
            let shift = usize::from(new == 0 && undef.is_some());
            if new == 0
                && let Some(undef) = undef
            {
                number(undef, Def::Inst { block: id, index: 0, result: 0 });
            }
            for (index, inst) in data.insts.iter().enumerate() {
                for (result, &dst) in inst.defs_in(&self.operands).iter().enumerate() {
                    let def =
                        Def::Inst { block: id, index: index_u32(index + shift), result: index_u32(result) };
                    number(dst, def);
                }
            }
            let term = data.term.as_ref().expect("reachable blocks are terminated");
            if let Terminator::Call { call, .. } = term {
                for (index, &dst) in self.operands[call.dsts.range()].iter().enumerate() {
                    number(dst, Def::CallResult { block: id, index: index_u32(index) });
                }
            }
            operand_count += data.params.len() + data.insts.iter().map(staged_list_len).sum::<usize>();
            operand_count += match term {
                Terminator::Call { call, .. } => call.dsts.len() + call.args.len(),
                Terminator::Return(values) => values.len(),
                _ => 0,
            };
            operand_count += term.edges().map(|(edge, _)| edge.args.len()).sum::<usize>();
            inst_count += data.insts.len() + shift;
        }
        (values, operand_count, inst_count)
    }
}

/// The pools of a body being written, with the numbering of values and blocks.
struct Out<'a> {
    operands: Vec<ValueId>,
    places: Vec<Place>,
    value_map: &'a [u32],
    block_map: &'a [u32],
    place_ids: &'a mut HashMap<Place, u32, Fast>,
    /// The operand pool of the builder.
    pool: &'a [ValueId],
}

impl Out<'_> {
    fn value(&self, v: ValueId) -> ValueId {
        ValueId(self.value_map[v.index()])
    }

    fn map_list(&mut self, values: &[ValueId]) -> List {
        if values.is_empty() {
            return List::EMPTY;
        }
        let start = index_u32(self.operands.len());
        for &v in values {
            let v = self.value(v);
            self.operands.push(v);
        }
        List { start, len: index_u32(values.len()) }
    }

    fn list(&mut self, list: List) -> List {
        if list.is_empty() {
            return List::EMPTY;
        }
        let start = index_u32(self.operands.len());
        for i in list.range() {
            let v = self.value(self.pool[i]);
            self.operands.push(v);
        }
        List { start, len: list.len }
    }

    fn place(&mut self, mut place: Place) -> PlaceId {
        place.uses_mut(|v| *v = ValueId(self.value_map[v.index()]));
        let next = index_u32(self.places.len());
        let id = *self.place_ids.entry(place).or_insert(next);
        if id == next {
            self.places.push(place);
        }
        PlaceId(id)
    }

    fn call(&mut self, call: &Call<Staged>) -> Call<Pooled> {
        let mut callee = call.callee;
        if let Some(v) = callee.value_mut() {
            *v = self.value(*v);
        }
        Call { dsts: self.list(call.dsts), callee, args: self.list(call.args), site: call.site }
    }

    fn inst(&mut self, inst: Inst<Staged>) -> Inst<Pooled> {
        match inst {
            Inst::Const { dst, value } => Inst::Const { dst: self.value(dst), value },
            Inst::Op { dst, op, args } => Inst::Op { dst: self.value(dst), op, args: self.list(args) },
            Inst::Alloc { dst, ty, site } => Inst::Alloc { dst: self.value(dst), ty, site },
            Inst::Load { dst, place } => Inst::Load { dst: self.value(dst), place: self.place(place) },
            Inst::Store { place, value } => {
                Inst::Store { place: self.place(place), value: self.value(value) }
            }
            Inst::MakeClosure { dst, func, captures } => {
                Inst::MakeClosure { dst: self.value(dst), func, captures: self.list(captures) }
            }
            Inst::Intrinsic { dst, name, args } => {
                Inst::Intrinsic { dst: dst.map(|d| self.value(d)), name, args: self.list(args) }
            }
            Inst::Havoc { reason } => Inst::Havoc { reason },
            Inst::Call(call) => Inst::Call(self.call(&call)),
        }
    }

    fn edge(&mut self, edge: &Edge<Staged>) -> Edge<Pooled> {
        Edge { block: BlockId(self.block_map[edge.block.index()]), args: self.list(edge.args) }
    }

    fn term(&mut self, term: Terminator<Staged>) -> Terminator<Pooled> {
        match term {
            Terminator::Goto(edge) => Terminator::Goto(self.edge(&edge)),
            Terminator::Branch { cond, then, else_ } => Terminator::Branch {
                cond: self.value(cond),
                then: self.edge(&then),
                else_: self.edge(&else_),
            },
            Terminator::Switch { on, arms, default } => Terminator::Switch {
                on: self.value(on),
                arms: arms.into_iter().map(|(c, e)| (c, self.edge(&e))).collect(),
                default: self.edge(&default),
            },
            Terminator::Call { call, normal, unwind } => Terminator::Call {
                call: self.call(&call),
                normal: self.edge(&normal),
                unwind: unwind.map(|u| self.edge(&u)),
            },
            Terminator::Return(values) => Terminator::Return(self.list(values)),
            Terminator::Throw(value) => Terminator::Throw(self.value(value)),
            Terminator::Unreachable => Terminator::Unreachable,
        }
    }
}

/// How many values the lists of a staged instruction hold.
fn staged_list_len(inst: &Inst<Staged>) -> usize {
    match inst {
        Inst::Op { args, .. } | Inst::Intrinsic { args, .. } | Inst::MakeClosure { captures: args, .. } => {
            args.len()
        }
        Inst::Call(call) => call.dsts.len() + call.args.len(),
        Inst::Const { .. }
        | Inst::Alloc { .. }
        | Inst::Load { .. }
        | Inst::Store { .. }
        | Inst::Havoc { .. } => 0,
    }
}

/// The value a value was found equal to, following and shortening the chain.
fn resolve(values: &mut [ValueData], value: ValueId) -> ValueId {
    let mut root = value;
    while values[root.index()].replaced != root {
        root = values[root.index()].replaced;
    }
    let mut at = value;
    while at != root {
        let next = values[at.index()].replaced;
        values[at.index()].replaced = root;
        at = next;
    }
    root
}

/// Calls `f` with every value a staged instruction reads, mutably.
fn staged_uses_mut(inst: &mut Inst<Staged>, operands: &mut [ValueId], mut f: impl FnMut(&mut ValueId)) {
    match inst {
        Inst::Const { .. } | Inst::Alloc { .. } | Inst::Havoc { .. } => {}
        Inst::Op { args, .. } | Inst::Intrinsic { args, .. } | Inst::MakeClosure { captures: args, .. } => {
            operands[args.range()].iter_mut().for_each(f);
        }
        Inst::Load { place, .. } => place.uses_mut(f),
        Inst::Store { place, value } => {
            place.uses_mut(&mut f);
            f(value);
        }
        Inst::Call(call) => {
            if let Some(v) = call.callee.value_mut() {
                f(v);
            }
            operands[call.args.range()].iter_mut().for_each(f);
        }
    }
}

/// Calls `f` with every value a staged terminator reads, apart from edge arguments,
/// mutably.
fn staged_term_uses_mut(
    term: &mut Terminator<Staged>,
    operands: &mut [ValueId],
    mut f: impl FnMut(&mut ValueId),
) {
    match term {
        Terminator::Goto(_) | Terminator::Unreachable => {}
        Terminator::Branch { cond, .. } => f(cond),
        Terminator::Switch { on, .. } => f(on),
        Terminator::Call { call, .. } => {
            if let Some(v) = call.callee.value_mut() {
                f(v);
            }
            operands[call.args.range()].iter_mut().for_each(f);
        }
        Terminator::Return(values) => operands[values.range()].iter_mut().for_each(f),
        Terminator::Throw(value) => f(value),
    }
}

/// The nearest common dominator of two blocks with dominators, by reverse postorder rank.
fn intersect(idom: &[BlockId], rank: &[u32], mut a: BlockId, mut b: BlockId) -> BlockId {
    while a != b {
        while rank[a.index()] > rank[b.index()] {
            a = idom[a.index()];
        }
        while rank[b.index()] > rank[a.index()] {
            b = idom[b.index()];
        }
    }
    a
}

#[allow(clippy::cast_possible_truncation)]
fn symbol_hash(text: &str) -> usize {
    let mut hasher = FastHasher::default();
    hasher.write(text.as_bytes());
    // The high bits are the best mixed; truncating them away on 32-bit targets only makes
    // probes longer.
    (hasher.finish() >> 16) as usize
}

/// A fast hash for small keys, after the one of Firefox and rustc. The maps it is used
/// for are only looked up, never iterated, so their order cannot reach any output.
type Fast = BuildHasherDefault<FastHasher>;

#[derive(Default)]
struct FastHasher(u64);

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(u64::from(n));
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}

pub(crate) fn index_u32(index: usize) -> u32 {
    u32::try_from(index).expect("fewer than 2^32 items")
}
