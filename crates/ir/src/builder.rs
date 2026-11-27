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
//! Walks use explicit stacks rather than recursion, so no input can exhaust the stack, and
//! a body larger than [`STEP_LIMIT`] is refused rather than built at any cost.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::body::{
    Block, BlockId, Body, BodyFlags, BodyKind, Call, Callee, Capture, Constant, Def, Edge, EdgeKind, FuncKey,
    Inst, OpKind, Param, ParamKind, Place, Span, Sym, Terminator, ValueId, ValueInfo,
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

#[derive(Debug)]
struct BlockData {
    params: Vec<ValueId>,
    /// Parameters before this index were declared by the front end, not by SSA
    /// construction, and are never removed.
    fixed: usize,
    insts: Vec<Inst>,
    spans: Vec<Span>,
    term: Option<Terminator>,
    term_span: Span,
    /// Distinct predecessors, in the order of their first edge into this block.
    preds: Vec<BlockId>,
    sealed: bool,
    /// Variables assigned in this block, each once, in the order of their first assignment.
    writes: Vec<Var>,
    /// Variables read in this block before any assignment in it, with the value that
    /// stands for the variable on entry until [`Builder::finish`] knows it.
    reads: Vec<(Var, ValueId)>,
    span: Span,
}

/// The value of a variable in a block so far.
#[derive(Clone, Copy, Debug)]
struct Slot {
    value: ValueId,
    /// Whether the block assigns the variable, rather than only reading it on entry.
    written: bool,
}

/// Builds one [`Body`]. See the [module documentation](self).
#[derive(Debug)]
pub struct Builder {
    func: FuncKey,
    kind: BodyKind,
    params: Vec<Param>,
    captures: Vec<Capture>,
    flags: BodyFlags,
    span: Span,
    symbols: Vec<Box<str>>,
    /// One more than the position of a symbol in `symbols`, or 0 for a free slot, found by
    /// the hash of its text and linear probing. Its length is a power of two and more than
    /// twice the number of symbols. Unlike a map with the text as key, it does not store
    /// every symbol a second time.
    symbol_slots: Vec<u32>,
    blocks: Vec<BlockData>,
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
}

impl Builder {
    /// A builder with an empty, sealed entry block.
    #[must_use]
    pub fn new(func: FuncKey, kind: BodyKind, span: Span) -> Self {
        let mut builder = Self {
            func,
            kind,
            params: Vec::new(),
            captures: Vec::new(),
            flags: BodyFlags::default(),
            span,
            symbols: Vec::new(),
            symbol_slots: Vec::new(),
            blocks: Vec::new(),
            values: Vec::new(),
            defs: HashMap::default(),
            var_names: Vec::new(),
            undef: None,
            allocs: 0,
            calls: 0,
            args: Vec::new(),
            entry_reads: Vec::new(),
        };
        let entry = builder.new_block(span);
        builder.blocks[entry.index()].sealed = true;
        builder
    }

    #[must_use]
    pub fn entry(&self) -> BlockId {
        BlockId::ENTRY
    }

    pub fn intern(&mut self, text: &str) -> Sym {
        if self.symbol_slots.len() <= 2 * self.symbols.len() {
            let size = (self.symbol_slots.len() * 2).max(32);
            self.symbol_slots = vec![0; size];
            for (i, symbol) in self.symbols.iter().enumerate() {
                let slot = free_slot(&self.symbol_slots, symbol);
                self.symbol_slots[slot] = index_u32(i + 1);
            }
        }
        let mask = self.symbol_slots.len() - 1;
        let mut slot = symbol_hash(text) & mask;
        loop {
            match self.symbol_slots[slot] {
                0 => break,
                n if &*self.symbols[n as usize - 1] == text => return Sym(n - 1),
                _ => slot = (slot + 1) & mask,
            }
        }
        let sym = Sym(index_u32(self.symbols.len()));
        self.symbols.push(text.into());
        self.symbol_slots[slot] = sym.0 + 1;
        sym
    }

    #[must_use]
    pub fn symbol(&self, sym: Sym) -> &str {
        &self.symbols[sym.index()]
    }

    /// Makes room for about this many values and blocks, as a front end can estimate
    /// from the size of the source.
    pub fn reserve(&mut self, values: usize, blocks: usize) {
        self.values.reserve(values);
        self.blocks.reserve(blocks);
        self.defs.reserve(values);
    }

    pub fn set_flag(&mut self, flag: BodyFlags) {
        self.flags.insert(flag);
    }

    /// Whether the body has grown past [`STEP_LIMIT`]. A front end should stop adding to
    /// it; [`Builder::finish`] will fail.
    #[must_use]
    pub fn exhausted(&self) -> bool {
        self.values.len() + self.blocks.len() > STEP_LIMIT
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
        self.blocks.push(BlockData {
            params: Vec::new(),
            fixed: 0,
            insts: Vec::new(),
            spans: Vec::new(),
            term: None,
            term_span: span,
            preds: Vec::new(),
            sealed: false,
            writes: Vec::new(),
            reads: Vec::new(),
            span,
        });
        BlockId(index_u32(self.blocks.len() - 1))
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
    pub fn is_sealed(&self, block: BlockId) -> bool {
        self.blocks[block.index()].sealed
    }

    #[must_use]
    pub fn is_terminated(&self, block: BlockId) -> bool {
        self.blocks[block.index()].term.is_some()
    }

    /// Whether any jump goes to the block yet.
    #[must_use]
    pub fn has_predecessors(&self, block: BlockId) -> bool {
        !self.blocks[block.index()].preds.is_empty()
    }

    fn new_value(&mut self, block: Option<BlockId>, span: Span) -> ValueId {
        let id = ValueId(index_u32(self.values.len()));
        self.values.push(ValueData { block, span, name: None, replaced: id });
        id
    }

    /// Appends an instruction that defines a value, built by `make` from the new value.
    pub fn define(&mut self, block: BlockId, span: Span, make: impl FnOnce(ValueId) -> Inst) -> ValueId {
        let dst = self.new_value(None, span);
        let inst = make(dst);
        debug_assert_eq!(inst.def(), Some(dst));
        let data = &mut self.blocks[block.index()];
        data.insts.push(inst);
        data.spans.push(span);
        dst
    }

    /// Appends an instruction that defines no value.
    pub fn effect(&mut self, block: BlockId, inst: Inst, span: Span) {
        debug_assert!(inst.def().is_none());
        let data = &mut self.blocks[block.index()];
        data.insts.push(inst);
        data.spans.push(span);
    }

    pub fn constant(&mut self, block: BlockId, value: Constant, span: Span) -> ValueId {
        self.define(block, span, |dst| Inst::Const { dst, value })
    }

    pub fn op(&mut self, block: BlockId, op: OpKind, args: Vec<ValueId>, span: Span) -> ValueId {
        self.define(block, span, |dst| Inst::Op { dst, op, args })
    }

    pub fn load(&mut self, block: BlockId, place: Place, span: Span) -> ValueId {
        self.define(block, span, |dst| Inst::Load { dst, place })
    }

    pub fn store(&mut self, block: BlockId, place: Place, value: ValueId, span: Span) {
        self.effect(block, Inst::Store { place, value }, span);
    }

    /// A fresh object; allocation sites are numbered in the order of these calls.
    pub fn alloc(&mut self, block: BlockId, ty: Option<Sym>, span: Span) -> ValueId {
        let site = self.allocs;
        self.allocs += 1;
        self.define(block, span, |dst| Inst::Alloc { dst, ty, site })
    }

    pub fn intrinsic(&mut self, block: BlockId, name: &str, args: Vec<ValueId>, span: Span) -> ValueId {
        let name = self.intern(name);
        self.define(block, span, |dst| Inst::Intrinsic { dst: Some(dst), name, args })
    }

    /// Ends a block. The arguments of each edge are those of the target's parameters
    /// that the front end declared; SSA construction adds the others.
    ///
    /// # Panics
    ///
    /// If the block already has a terminator, or an edge goes to a sealed block.
    pub fn terminate(&mut self, block: BlockId, term: Terminator, span: Span) {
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
    pub fn call(
        &mut self,
        block: BlockId,
        callee: Callee,
        args: Vec<ValueId>,
        results: usize,
        unwind: Option<Edge>,
        span: Span,
    ) -> (BlockId, Vec<ValueId>) {
        let dsts: Vec<ValueId> = (0..results).map(|_| self.new_value(None, span)).collect();
        let site = self.calls;
        self.calls += 1;
        let call = Call { dsts: dsts.clone(), callee, args, site };
        let Some(unwind) = unwind else {
            let data = &mut self.blocks[block.index()];
            data.insts.push(Inst::Call(call));
            data.spans.push(span);
            return (block, dsts);
        };
        let normal = self.new_block(span);
        self.terminate(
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
        let mut root = value;
        while self.values[root.index()].replaced != root {
            root = self.values[root.index()].replaced;
        }
        let mut at = value;
        while at != root {
            let next = self.values[at.index()].replaced;
            self.values[at.index()].replaced = root;
            at = next;
        }
        root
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
        if !self.blocks[0].preds.is_empty() {
            return Err(BuildError::EntryHasPredecessors);
        }
        if self.exhausted() {
            return Err(BuildError::TooLarge);
        }
        let order = self.reverse_postorder()?;
        let mut live = vec![false; self.blocks.len()];
        for &b in &order {
            live[b.index()] = true;
        }
        let placed = self.construct_ssa(&order, &live)?;
        if placed {
            self.remove_trivial_params(&order, &live);
            self.remove_unneeded_params(&order, &live);
        }
        self.thread_jumps(&order);
        let order = self.reverse_postorder()?;
        let mut live = vec![false; self.blocks.len()];
        for &b in &order {
            live[b.index()] = true;
        }
        Ok(self.renumber(&order, &live))
    }

    /// Replaces each read of a variable on entry to a block by the definition that reaches
    /// it, with parameters at the iterated dominance frontier of the blocks that assign
    /// the variable, as Cytron et al. describe in "Efficiently Computing Static Single
    /// Assignment Form and the Control Dependence Graph" (1991). Only variables read on
    /// entry to some reachable block get parameters, and renaming is one walk over the
    /// dominator tree, so the cost is linear in the size of the body and the dominance
    /// frontiers. Returns whether any parameter was placed.
    fn construct_ssa(&mut self, order: &[BlockId], live: &[bool]) -> Result<bool, BuildError> {
        let vars = self.var_names.len();
        // Reads in unreachable blocks see nothing.
        let mut global = vec![false; vars];
        // The first read of each variable, which orders parameters as reads first needed
        // them.
        let mut first_read = vec![u32::MAX; vars];
        let mut any = false;
        for (i, &reachable) in live.iter().enumerate() {
            if reachable {
                for &(var, value) in &self.blocks[i].reads {
                    global[var.0 as usize] = true;
                    first_read[var.0 as usize] = first_read[var.0 as usize].min(value.0);
                    any = true;
                }
            } else if !self.blocks[i].reads.is_empty() {
                let undef = self.undef();
                for (_, value) in std::mem::take(&mut self.blocks[i].reads) {
                    self.values[value.index()].replaced = undef;
                }
            }
        }
        if !any {
            return Ok(false);
        }
        let n = self.blocks.len();
        let mut rank = vec![u32::MAX; n];
        for (i, &b) in order.iter().enumerate() {
            rank[b.index()] = index_u32(i);
        }
        let idom = self.dominators(order, &rank, live);
        let frontiers = self.frontiers(order, &idom, live)?;

        let (def_start, def_blocks) = self.def_blocks(order, &global);
        // Parameters at the iterated dominance frontier, variable by variable in the order
        // of their first reads, which is the order of the parameters in each block.
        let mut by_first_read: Vec<u32> = (0..index_u32(vars)).filter(|&v| global[v as usize]).collect();
        by_first_read.sort_unstable_by_key(|&v| first_read[v as usize]);
        let mut placed_for = vec![u32::MAX; n];
        let mut queued_for = vec![u32::MAX; n];
        let mut work = Vec::new();
        let mut param_vars: Vec<Vec<Var>> = vec![Vec::new(); n];
        let mut steps = 0usize;
        for v in by_first_read {
            let v = v as usize;
            let defs = &def_blocks[def_start[v] as usize..def_start[v + 1] as usize];
            if defs.is_empty() {
                continue;
            }
            let stamp = index_u32(v);
            for &b in defs {
                queued_for[b.index()] = stamp;
                work.push(b);
            }
            while let Some(x) = work.pop() {
                for &y in frontiers.of(x) {
                    steps += 1;
                    if placed_for[y.index()] == stamp {
                        continue;
                    }
                    placed_for[y.index()] = stamp;
                    param_vars[y.index()].push(Var(stamp));
                    if queued_for[y.index()] != stamp {
                        queued_for[y.index()] = stamp;
                        work.push(y);
                    }
                }
            }
            if steps > STEP_LIMIT {
                return Err(BuildError::TooLarge);
            }
        }
        let mut placed = false;
        for &b in order {
            let span = self.blocks[b.index()].span;
            for &var in &param_vars[b.index()] {
                let param = self.new_value(Some(b), span);
                self.values[param.index()].name = self.var_names.get(var.0 as usize).copied().flatten();
                self.blocks[b.index()].params.push(param);
                placed = true;
            }
        }
        if self.exhausted() {
            return Err(BuildError::TooLarge);
        }
        self.rename(order, &rank, &idom, &global, &param_vars);
        Ok(placed)
    }

    /// The reachable blocks assigning each variable in `global`, grouped by variable, in
    /// reverse postorder within each group: variable `v` has
    /// `blocks[start[v] as usize..start[v + 1] as usize]`.
    fn def_blocks(&self, order: &[BlockId], global: &[bool]) -> (Vec<u32>, Vec<BlockId>) {
        let vars = global.len();
        let mut start = vec![0u32; vars + 1];
        for &b in order {
            for var in &self.blocks[b.index()].writes {
                if global[var.0 as usize] {
                    start[var.0 as usize + 1] += 1;
                }
            }
        }
        for i in 0..vars {
            start[i + 1] += start[i];
        }
        let mut blocks = vec![BlockId(0); start[vars] as usize];
        let mut fill = start.clone();
        for &b in order {
            for var in &self.blocks[b.index()].writes {
                if global[var.0 as usize] {
                    blocks[fill[var.0 as usize] as usize] = b;
                    fill[var.0 as usize] += 1;
                }
            }
        }
        (start, blocks)
    }

    /// The immediate dominator of each reachable block, by the algorithm of Cooper, Harvey
    /// and Kennedy; the entry's is itself.
    fn dominators(&self, order: &[BlockId], rank: &[u32], live: &[bool]) -> Vec<BlockId> {
        const NONE: BlockId = BlockId(u32::MAX);
        let mut idom = vec![NONE; self.blocks.len()];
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
                    new = if new == NONE { p } else { intersect(&idom, rank, p, new) };
                }
                if idom[b.index()] != new {
                    idom[b.index()] = new;
                    changed = true;
                }
            }
        }
        idom
    }

    /// The dominance frontier of each reachable block.
    fn frontiers(&self, order: &[BlockId], idom: &[BlockId], live: &[bool]) -> Result<Frontiers, BuildError> {
        let n = self.blocks.len();
        let mut start = vec![0u32; n + 1];
        let mut last = vec![u32::MAX; n];
        let mut total = 0usize;
        // Counts first, then fills, walking up from each predecessor of a join to the
        // join's immediate dominator.
        for pass in 0..2 {
            let mut fill = if pass == 1 { start.clone() } else { Vec::new() };
            let mut entries = if pass == 1 { vec![BlockId(0); total] } else { Vec::new() };
            last.fill(u32::MAX);
            for &b in order {
                let preds = &self.blocks[b.index()].preds;
                if preds.iter().filter(|p| live[p.index()]).take(2).count() < 2 {
                    continue;
                }
                for &p in preds {
                    if !live[p.index()] {
                        continue;
                    }
                    let mut runner = p;
                    while runner != idom[b.index()] {
                        if last[runner.index()] != b.0 {
                            last[runner.index()] = b.0;
                            if pass == 0 {
                                start[runner.index() + 1] += 1;
                                total += 1;
                                if total > STEP_LIMIT {
                                    return Err(BuildError::TooLarge);
                                }
                            } else {
                                entries[fill[runner.index()] as usize] = b;
                                fill[runner.index()] += 1;
                            }
                        }
                        runner = idom[runner.index()];
                    }
                }
            }
            if pass == 0 {
                for i in 0..n {
                    start[i + 1] += start[i];
                }
            } else {
                return Ok(Frontiers { start, entries });
            }
        }
        unreachable!("the second pass returns")
    }

    /// Gives each read on entry to a block, and each parameter on each edge, the
    /// definition that reaches it, walking the dominator tree with the current definition
    /// of every variable.
    fn rename(
        &mut self,
        order: &[BlockId],
        rank: &[u32],
        idom: &[BlockId],
        global: &[bool],
        param_vars: &[Vec<Var>],
    ) {
        const NONE: ValueId = ValueId(u32::MAX);
        let n = self.blocks.len();
        // Children in the dominator tree, in reverse postorder.
        let mut child_start = vec![0u32; n + 1];
        for &b in order.iter().skip(1) {
            child_start[idom[b.index()].index() + 1] += 1;
        }
        for i in 0..n {
            child_start[i + 1] += child_start[i];
        }
        let mut children = vec![BlockId(0); order.len().saturating_sub(1)];
        let mut fill = child_start.clone();
        for &b in order.iter().skip(1) {
            let parent = idom[b.index()].index();
            children[fill[parent] as usize] = b;
            fill[parent] += 1;
        }
        debug_assert!(order.iter().all(|b| rank[b.index()] != u32::MAX));

        let undef = self.undef();
        let mut current = vec![NONE; global.len()];
        // Definitions replaced on the way down, restored on the way up.
        let mut undo: Vec<(Var, ValueId)> = Vec::new();
        // Each entry is a block, the length of `undo` before it, and its next child.
        let mut stack: Vec<(BlockId, usize, u32)> = Vec::new();
        let mut enter = Some(BlockId::ENTRY);
        loop {
            if let Some(b) = enter.take() {
                let mark = undo.len();
                let data = &self.blocks[b.index()];
                let fixed = data.fixed;
                for (i, &var) in param_vars[b.index()].iter().enumerate() {
                    let param = self.blocks[b.index()].params[fixed + i];
                    undo.push((var, current[var.0 as usize]));
                    current[var.0 as usize] = param;
                }
                let reads = std::mem::take(&mut self.blocks[b.index()].reads);
                for &(var, value) in &reads {
                    let mut found = current[var.0 as usize];
                    if found == NONE || self.resolve(found) == value {
                        found = undef;
                    }
                    self.values[value.index()].replaced = found;
                    self.entry_reads.push(value);
                }
                for i in 0..self.blocks[b.index()].writes.len() {
                    let var = self.blocks[b.index()].writes[i];
                    if global[var.0 as usize] {
                        let value = self.defs[&(var, b)].value;
                        undo.push((var, current[var.0 as usize]));
                        current[var.0 as usize] = value;
                    }
                }
                if let Some(mut term) = self.blocks[b.index()].term.take() {
                    term.for_each_edge_mut(|edge, _| {
                        for &var in &param_vars[edge.block.index()] {
                            let value = current[var.0 as usize];
                            edge.args.push(if value == NONE { undef } else { value });
                        }
                    });
                    self.blocks[b.index()].term = Some(term);
                }
                stack.push((b, mark, child_start[b.index()]));
            }
            let Some(top) = stack.last_mut() else { break };
            let (b, mark, next) = *top;
            if next < child_start[b.index() + 1] {
                top.2 += 1;
                enter = Some(children[next as usize]);
                continue;
            }
            stack.pop();
            for (var, old) in undo.drain(mark..).rev() {
                current[var.0 as usize] = old;
            }
        }
    }

    /// Lets jumps to a block that only jumps on go straight to its target. The normal
    /// edges of calls are left alone, so that call results keep a block of their own.
    fn thread_jumps(&mut self, order: &[BlockId]) {
        let forward: Vec<Option<Edge>> = self
            .blocks
            .iter()
            .enumerate()
            .map(|(i, data)| match &data.term {
                Some(Terminator::Goto(edge))
                    if i != 0
                        && data.params.is_empty()
                        && data.insts.is_empty()
                        && edge.block.index() != i =>
                {
                    Some(edge.clone())
                }
                _ => None,
            })
            .collect();
        let resolve = |mut edge: Edge| {
            // A cycle of empty blocks is left as it is after as many steps as there are blocks.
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

    fn reverse_postorder(&self) -> Result<Vec<BlockId>, BuildError> {
        let mut visited = vec![false; self.blocks.len()];
        let mut post = Vec::new();
        // Each entry is a block and the position of its next successor to visit.
        let mut stack: Vec<(BlockId, usize)> = vec![(BlockId::ENTRY, 0)];
        visited[0] = true;
        while let Some(&mut (block, ref mut next)) = stack.last_mut() {
            let term = self.blocks[block.index()].term.as_ref().ok_or(BuildError::Unterminated(block))?;
            if let Some(succ) = term.successors().nth(*next) {
                *next += 1;
                if !visited[succ.index()] {
                    visited[succ.index()] = true;
                    stack.push((succ, 0));
                }
            } else {
                post.push(block);
                stack.pop();
            }
        }
        post.reverse();
        Ok(post)
    }

    /// The arguments that parameter `index` of `block` receives over edges from `live`
    /// predecessors, into `self.args`, or false if an edge lacks one.
    fn collect_args(&mut self, block: BlockId, index: usize, live: &[bool]) -> bool {
        let mut args = std::mem::take(&mut self.args);
        args.clear();
        let mut complete = true;
        for &pred in &self.blocks[block.index()].preds {
            if !live[pred.index()] {
                continue;
            }
            let Some(term) = &self.blocks[pred.index()].term else { continue };
            for (edge, kind) in term.edges() {
                if edge.block == block {
                    match Self::arg_index(index, kind).and_then(|at| edge.args.get(at)) {
                        Some(&arg) => args.push(arg),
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
    fn remove_trivial_params(&mut self, order: &[BlockId], live: &[bool]) {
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
                    if !self.collect_args(block, index, live) {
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
            self.drop_params(order, live, |builder, param| builder.values[param.index()].replaced == param);
        }
    }

    /// Removes the parameters that no read of a variable needs, directly or through the
    /// arguments of parameters that are needed.
    fn remove_unneeded_params(&mut self, order: &[BlockId], live: &[bool]) {
        let mut needed = vec![false; self.values.len()];
        let mut param_index = vec![u32::MAX; self.values.len()];
        let mut work = Vec::new();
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
            if !self.collect_args(block, index, live) {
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
        self.drop_params(order, live, |_, param| needed[param.index()]);
    }

    /// Keeps the parameters added by SSA construction for which `keep` holds, and the
    /// matching arguments of edges from live predecessors.
    fn drop_params(&mut self, order: &[BlockId], live: &[bool], keep: impl Fn(&mut Self, ValueId) -> bool) {
        let mut mask = Vec::new();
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
                if !live[pred.index()] {
                    continue;
                }
                let Some(term) = self.blocks[pred.index()].term.as_mut() else { continue };
                term.for_each_edge_mut(|edge, kind| {
                    if edge.block != block {
                        return;
                    }
                    let offset = usize::from(kind == EdgeKind::Unwind);
                    let mut at = 0;
                    edge.args.retain(|_| {
                        at += 1;
                        mask.get(at - 1 + offset).copied().unwrap_or(true)
                    });
                });
            }
        }
    }

    /// Replaces every operand of the reachable blocks by what stands for it, and tells
    /// whether the undefined value is among them.
    fn resolve_operands(&mut self, order: &[BlockId]) -> bool {
        let mut undef_used = false;
        let undef = self.undef;
        for &old in order {
            let mut data = std::mem::take(&mut self.blocks[old.index()].insts);
            for inst in &mut data {
                inst.uses_mut(|v| {
                    *v = self.resolve(*v);
                    undef_used |= Some(*v) == undef;
                });
            }
            self.blocks[old.index()].insts = data;
            let Some(mut term) = self.blocks[old.index()].term.take() else { continue };
            term.uses_mut(|v| {
                *v = self.resolve(*v);
                undef_used |= Some(*v) == undef;
            });
            term.for_each_edge_mut(|edge, _| {
                for arg in &mut edge.args {
                    *arg = self.resolve(*arg);
                    undef_used |= Some(*arg) == undef;
                }
            });
            self.blocks[old.index()].term = Some(term);
        }
        undef_used
    }
    fn renumber(mut self, order: &[BlockId], live: &[bool]) -> Body {
        let mut block_map = vec![u32::MAX; self.blocks.len()];
        for (new, &old) in order.iter().enumerate() {
            block_map[old.index()] = index_u32(new);
        }
        let undef_used = self.resolve_operands(order);
        let undef = self.undef;
        let mut value_map = vec![u32::MAX; self.values.len()];
        let mut values: Vec<ValueInfo> = Vec::new();
        let mut number = |old: ValueId, def: Def, map: &mut Vec<u32>, data: &[ValueData]| {
            map[old.index()] = index_u32(values.len());
            let d = &data[old.index()];
            values.push(ValueInfo { def, span: d.span, name: d.name });
        };
        let mut blocks = Vec::with_capacity(order.len());
        for (new, &old) in order.iter().enumerate() {
            let id = BlockId(index_u32(new));
            let data = &mut self.blocks[old.index()];
            for (index, &param) in data.params.iter().enumerate() {
                number(
                    param,
                    Def::Param { block: id, index: index_u32(index) },
                    &mut value_map,
                    &self.values,
                );
            }
            let mut insts = std::mem::take(&mut data.insts);
            let mut spans = std::mem::take(&mut data.spans);
            if new == 0
                && undef_used
                && let Some(undef) = undef
            {
                insts.insert(0, Inst::Const { dst: undef, value: Constant::Undef });
                spans.insert(0, Span::default());
            }
            for (index, inst) in insts.iter().enumerate() {
                for (result, &dst) in inst.defs().iter().enumerate() {
                    let def = Def::Inst { block: id, index: index_u32(index), result: index_u32(result) };
                    number(dst, def, &mut value_map, &self.values);
                }
            }
            let term = data.term.take().expect("reachable blocks are terminated");
            if let Terminator::Call { call, .. } = &term {
                for (index, &dst) in call.dsts.iter().enumerate() {
                    number(
                        dst,
                        Def::CallResult { block: id, index: index_u32(index) },
                        &mut value_map,
                        &self.values,
                    );
                }
            }
            blocks.push(Block {
                params: std::mem::take(&mut data.params),
                insts,
                spans,
                term,
                term_span: data.term_span,
                span: data.span,
            });
        }
        let map = |v: &mut ValueId| *v = ValueId(value_map[v.index()]);
        for block in &mut blocks {
            block.params.iter_mut().for_each(map);
            for inst in &mut block.insts {
                inst.uses_mut(map);
                inst.defs_mut().iter_mut().for_each(map);
            }
            block.term.uses_mut(map);
            if let Terminator::Call { call, .. } = &mut block.term {
                call.dsts.iter_mut().for_each(map);
            }
            block.term.for_each_edge_mut(|edge, _| {
                edge.block = BlockId(block_map[edge.block.index()]);
                edge.args.iter_mut().for_each(map);
            });
        }
        debug_assert_eq!(live.len(), block_map.len());
        Body {
            func: self.func,
            kind: self.kind,
            params: self.params,
            captures: self.captures,
            blocks,
            values,
            symbols: self.symbols,
            flags: self.flags,
            span: self.span,
        }
    }
}

/// The dominance frontiers of the blocks of a builder, as ranges into one array.
struct Frontiers {
    start: Vec<u32>,
    entries: Vec<BlockId>,
}

impl Frontiers {
    fn of(&self, block: BlockId) -> &[BlockId] {
        &self.entries[self.start[block.index()] as usize..self.start[block.index() + 1] as usize]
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

/// The position for `text` in a table of symbol slots with free slots left.
fn free_slot(slots: &[u32], text: &str) -> usize {
    let mask = slots.len() - 1;
    let mut slot = symbol_hash(text) & mask;
    while slots[slot] != 0 {
        slot = (slot + 1) & mask;
    }
    slot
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
