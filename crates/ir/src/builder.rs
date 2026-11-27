//! Building a body straight from syntax, with SSA form constructed on the way.
//!
//! The construction is the one of Braun et al., "Simple and Efficient Construction of
//! Static Single Assignment Form" (CC 2013), with block parameters in place of phi
//! nodes. A front end assigns source variables with [`Builder::write_var`] and reads them
//! with [`Builder::read_var`]; the builder looks up the definition that reaches the read
//! and adds block parameters where definitions meet. A block is *sealed* once all jumps
//! into it are known; until then, reads in it get provisional parameters that are
//! completed when it is sealed. Parameters that turn out to receive a single value are
//! removed, during construction and once more in [`Builder::finish`], which also lets
//! jumps to empty blocks go straight on, drops unreachable blocks, and numbers blocks and
//! values canonically.
//!
//! Lookups walk explicit stacks rather than recursing, so no input can exhaust the stack.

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
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unterminated(block) => write!(f, "block {block} has no terminator"),
            Self::EntryHasPredecessors => f.write_str("the entry block is the target of a jump"),
        }
    }
}

impl std::error::Error for BuildError {}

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
    incomplete: Vec<(Var, ValueId)>,
    span: Span,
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
    defs: HashMap<(Var, BlockId), ValueId, Fast>,
    var_names: Vec<Option<Sym>>,
    undef: Option<ValueId>,
    allocs: u32,
    calls: u32,
    /// A buffer for the arguments of a parameter, kept between calls.
    args: Vec<ValueId>,
}

/// A step of [`Builder::read_var`] waiting for the values of a merge block's
/// predecessors.
struct Frame {
    block: BlockId,
    param: ValueId,
    preds: Vec<BlockId>,
    next: usize,
    chain: Vec<BlockId>,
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
            incomplete: Vec::new(),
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
        self.defs.insert((var, block), value);
    }

    /// The value of a variable at the end of what has been built of `block`.
    pub fn read_var(&mut self, var: Var, block: BlockId) -> ValueId {
        let mut stack: Vec<Frame> = Vec::new();
        let mut walk = Some(block);
        loop {
            let mut value = None;
            if let Some(start) = walk.take() {
                match self.walk(var, start) {
                    Ok(found) => value = Some(found),
                    Err((merge, chain)) => {
                        let param = self.add_var_param(merge, var);
                        self.defs.insert((var, merge), param);
                        let preds = self.blocks[merge.index()].preds.clone();
                        stack.push(Frame { block: merge, param, preds, next: 0, chain });
                    }
                }
            }
            // Hand values up the stack and finish the frames that have all of theirs.
            loop {
                if let Some(found) = value.take() {
                    let Some(frame) = stack.last_mut() else { return found };
                    let (pred, target) = (frame.preds[frame.next], frame.block);
                    frame.next += 1;
                    self.push_arg(pred, target, found);
                }
                let Some(frame) = stack.pop() else { break };
                if frame.next < frame.preds.len() {
                    walk = Some(frame.preds[frame.next]);
                    stack.push(frame);
                    break;
                }
                let found = self.remove_if_trivial(frame.param);
                self.defs.insert((var, frame.block), found);
                for b in frame.chain {
                    self.defs.insert((var, b), found);
                }
                value = Some(found);
            }
        }
    }

    /// Follows single predecessors up from `start` until a definition or a block where
    /// the lookup cannot continue directly. Returns the value, recorded for every block
    /// passed, or the merge block that needs a parameter with the blocks passed on the way.
    fn walk(&mut self, var: Var, start: BlockId) -> Result<ValueId, (BlockId, Vec<BlockId>)> {
        let mut chain = Vec::new();
        let mut block = start;
        let value = loop {
            if let Some(&value) = self.defs.get(&(var, block)) {
                break self.resolve(value);
            }
            let data = &self.blocks[block.index()];
            if !data.sealed {
                let param = self.add_var_param(block, var);
                self.blocks[block.index()].incomplete.push((var, param));
                self.defs.insert((var, block), param);
                break param;
            }
            match data.preds.as_slice() {
                [] => break self.undef(),
                // Only blocks that cannot be reached form a cycle of single predecessors.
                [_] if chain.len() > self.blocks.len() => break self.undef(),
                [pred] => {
                    chain.push(block);
                    block = *pred;
                }
                _ => return Err((block, chain)),
            }
        };
        for b in chain {
            self.defs.insert((var, b), value);
        }
        Ok(value)
    }

    fn add_var_param(&mut self, block: BlockId, var: Var) -> ValueId {
        let span = self.blocks[block.index()].span;
        let param = self.new_value(Some(block), span);
        self.values[param.index()].name = self.var_names.get(var.0 as usize).copied().flatten();
        self.blocks[block.index()].params.push(param);
        param
    }

    fn undef(&mut self) -> ValueId {
        if let Some(undef) = self.undef {
            return undef;
        }
        let undef = self.new_value(None, Span::default());
        self.undef = Some(undef);
        undef
    }

    /// Appends an argument to every edge from `pred` to `target`.
    fn push_arg(&mut self, pred: BlockId, target: BlockId, value: ValueId) {
        let term = self.blocks[pred.index()].term.as_mut().expect("a predecessor has a terminator");
        term.for_each_edge_mut(|edge, _| {
            if edge.block == target {
                edge.args.push(value);
            }
        });
    }

    /// Marks a block as having all its predecessors and completes the parameters that
    /// reads in it added.
    pub fn seal(&mut self, block: BlockId) {
        if self.blocks[block.index()].sealed {
            return;
        }
        self.blocks[block.index()].sealed = true;
        let incomplete = std::mem::take(&mut self.blocks[block.index()].incomplete);
        for (var, param) in incomplete {
            let preds = self.blocks[block.index()].preds.clone();
            for pred in preds {
                let value = self.read_var(var, pred);
                self.push_arg(pred, block, value);
            }
            self.remove_if_trivial(param);
        }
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

    /// Removes a parameter of `block` that receives only one value besides itself, and
    /// returns what stands for it.
    fn remove_if_trivial(&mut self, param: ValueId) -> ValueId {
        let param = self.resolve(param);
        let Some((block, index)) = self.param_position(param) else { return param };
        self.remove_if_trivial_at(block, index, None).unwrap_or(param)
    }

    fn param_position(&self, param: ValueId) -> Option<(BlockId, usize)> {
        let block = self.values[param.index()].block?;
        let index = self.blocks[block.index()].params.iter().position(|&p| p == param)?;
        Some((block, index))
    }

    /// The single value that parameter `index` of `block` receives, apart from itself,
    /// over edges from `live` predecessors (all if `None`), and removes the parameter if
    /// there is one. Returns the replacement.
    fn remove_if_trivial_at(
        &mut self,
        block: BlockId,
        index: usize,
        live: Option<&[bool]>,
    ) -> Option<ValueId> {
        let data = &self.blocks[block.index()];
        if index < data.fixed {
            return None;
        }
        let param = data.params[index];
        let mut args = std::mem::take(&mut self.args);
        args.clear();
        for &pred in &data.preds {
            if live.is_some_and(|live| !live[pred.index()]) {
                continue;
            }
            let Some(term) = &self.blocks[pred.index()].term else { continue };
            for (edge, kind) in term.edges() {
                if edge.block == block {
                    let Some(&arg) = Self::arg_index(index, kind).and_then(|at| edge.args.get(at)) else {
                        self.args = args;
                        return None;
                    };
                    args.push(arg);
                }
            }
        }
        let mut same = None;
        let mut trivial = true;
        for &arg in &args {
            let arg = self.resolve(arg);
            if arg == param || Some(arg) == same {
                continue;
            }
            if same.is_some() {
                trivial = false;
                break;
            }
            same = Some(arg);
        }
        self.args = args;
        if !trivial {
            return None;
        }
        let same = same.unwrap_or_else(|| self.undef());
        self.blocks[block.index()].params.remove(index);
        for i in 0..self.blocks[block.index()].preds.len() {
            let pred = self.blocks[block.index()].preds[i];
            if let Some(term) = self.blocks[pred.index()].term.as_mut() {
                term.for_each_edge_mut(|edge, kind| {
                    if edge.block == block
                        && let Some(at) = Self::arg_index(index, kind)
                        && at < edge.args.len()
                    {
                        edge.args.remove(at);
                    }
                });
            }
        }
        self.values[param.index()].replaced = same;
        Some(same)
    }

    /// Seals what is left unsealed, drops unreachable blocks, removes parameters that
    /// receive a single value, and numbers blocks in reverse postorder and values in the
    /// order of their definitions.
    ///
    /// # Errors
    ///
    /// If a reachable block has no terminator, or the entry block is a jump target.
    pub fn finish(mut self) -> Result<Body, BuildError> {
        for i in 0..self.blocks.len() {
            let block = BlockId(index_u32(i));
            if self.blocks[i].term.is_some() || !self.blocks[i].preds.is_empty() {
                self.seal(block);
            }
        }
        if !self.blocks[0].preds.is_empty() {
            return Err(BuildError::EntryHasPredecessors);
        }
        let order = self.reverse_postorder()?;
        let mut live = vec![false; self.blocks.len()];
        for &b in &order {
            live[b.index()] = true;
        }
        self.remove_trivial_params(&order, &live);
        self.thread_jumps(&order);
        let order = self.reverse_postorder()?;
        let mut live = vec![false; self.blocks.len()];
        for &b in &order {
            live[b.index()] = true;
        }
        Ok(self.renumber(&order, &live))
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

    fn remove_trivial_params(&mut self, order: &[BlockId], live: &[bool]) {
        loop {
            let mut changed = false;
            for &block in order {
                let mut index = self.blocks[block.index()].params.len();
                while index > self.blocks[block.index()].fixed {
                    index -= 1;
                    if self.remove_if_trivial_at(block, index, Some(live)).is_some() {
                        changed = true;
                    }
                }
            }
            if !changed {
                return;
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
