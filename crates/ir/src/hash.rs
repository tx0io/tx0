//! The fingerprint of a body.

use tx0_fingerprint::{Fingerprint, StableHash, StableHasher};

use crate::body::{
    Block, Body, Call, Callee, Constant, Edge, Inst, List, OpKind, Place, Pooled, Sym, Terminator, ValueId,
};

/// The domain of body fingerprints. A new version is needed whenever the encoding below
/// changes.
pub const BODY_DOMAIN: &str = "tx0 ir body v1";

impl Body {
    /// A fingerprint of what the body does: its key, kind, parameters, captures, blocks
    /// and flags. Symbols are hashed by their text, so the numbering of the symbol table
    /// does not matter. Spans and the names of values are left out, so moving a function
    /// or renaming a local keeps the fingerprint, and analyses keyed by it are reused.
    #[must_use]
    pub fn fingerprint(&self) -> Fingerprint {
        Fingerprint::of(BODY_DOMAIN, self)
    }
}

impl StableHash for Body {
    fn stable_hash(&self, h: &mut StableHasher) {
        let cx = Cx { body: self };
        h.write(&*self.func.package);
        h.write(&*self.func.path);
        h.write(&(self.kind as u8));
        h.write(&self.params.len());
        for param in &self.params {
            cx.sym(h, param.name);
            h.write(&(param.kind as u8));
        }
        h.write(&self.captures.len());
        for capture in &self.captures {
            cx.sym(h, capture.name);
            h.write(&capture.by_cell);
        }
        h.write(&self.flags.0);
        h.write(&self.blocks.len());
        for block in &self.blocks {
            cx.block(h, block);
        }
    }
}

struct Cx<'a> {
    body: &'a Body,
}

fn value(h: &mut StableHasher, v: ValueId) {
    h.write(&v.0);
}

fn values(h: &mut StableHasher, vs: &[ValueId]) {
    h.write(&vs.len());
    for &v in vs {
        value(h, v);
    }
}

impl Cx<'_> {
    fn sym(&self, h: &mut StableHasher, sym: Sym) {
        h.write(self.body.symbol(sym));
    }

    fn list(&self, h: &mut StableHasher, list: List) {
        values(h, self.body.list(list));
    }

    fn block(&self, h: &mut StableHasher, block: &Block) {
        self.list(h, block.params);
        h.write(&(block.len as usize));
        for inst in &self.body.insts[block.range()] {
            self.inst(h, inst);
        }
        self.term(h, &block.term);
    }

    fn constant(&self, h: &mut StableHasher, c: &Constant) {
        match c {
            Constant::Undef => h.write(&0u8),
            Constant::Null => h.write(&1u8),
            Constant::Bool(b) => {
                h.write(&2u8);
                h.write(b);
            }
            Constant::Int(i) => {
                h.write(&3u8);
                h.write(i);
            }
            Constant::Number(text) => {
                h.write(&4u8);
                h.write(&**text);
            }
            Constant::Str(bytes) => {
                h.write(&5u8);
                h.write(&bytes.len());
                h.write_raw(bytes);
            }
            Constant::Zero => h.write(&6u8),
            Constant::Func(sym) => {
                h.write(&7u8);
                self.sym(h, *sym);
            }
        }
    }

    fn op(&self, h: &mut StableHasher, op: OpKind) {
        h.write(op.name());
        match op {
            OpKind::Convert(sym) | OpKind::TypeAssert(sym) | OpKind::TypeIs(sym) | OpKind::Opaque(sym) => {
                self.sym(h, sym);
            }
            _ => {}
        }
    }

    fn place(&self, h: &mut StableHasher, place: &Place) {
        match *place {
            Place::Field { base, field } => {
                h.write(&0u8);
                value(h, base);
                self.sym(h, field);
            }
            Place::Index { base, key } => {
                h.write(&1u8);
                value(h, base);
                h.write(&key.map(|k| k.0));
            }
            Place::Dynamic { base, key } => {
                h.write(&2u8);
                value(h, base);
                value(h, key);
            }
            Place::Global(sym) => {
                h.write(&3u8);
                self.sym(h, sym);
            }
            Place::Cell(v) => {
                h.write(&4u8);
                value(h, v);
            }
            Place::Deref(v) => {
                h.write(&5u8);
                value(h, v);
            }
        }
    }

    fn inst(&self, h: &mut StableHasher, inst: &Inst<Pooled>) {
        match inst {
            Inst::Const { dst, value: c } => {
                h.write(&0u8);
                value(h, *dst);
                self.constant(h, c);
            }
            Inst::Op { dst, op, args } => {
                h.write(&1u8);
                value(h, *dst);
                self.op(h, *op);
                self.list(h, *args);
            }
            Inst::Alloc { dst, ty, site } => {
                h.write(&2u8);
                value(h, *dst);
                h.write(&ty.map(|t| self.body.symbol(t)));
                h.write(site);
            }
            Inst::Load { dst, place } => {
                h.write(&3u8);
                value(h, *dst);
                self.place(h, self.body.place(*place));
            }
            Inst::Store { place, value: v } => {
                h.write(&4u8);
                self.place(h, self.body.place(*place));
                value(h, *v);
            }
            Inst::MakeClosure { dst, func, captures } => {
                h.write(&5u8);
                value(h, *dst);
                self.sym(h, *func);
                self.list(h, *captures);
            }
            Inst::Intrinsic { dst, name, args } => {
                h.write(&6u8);
                h.write(&dst.map(|d| d.0));
                self.sym(h, *name);
                self.list(h, *args);
            }
            Inst::Havoc { reason } => {
                h.write(&7u8);
                self.sym(h, *reason);
            }
            Inst::Call(call) => {
                h.write(&8u8);
                self.call(h, call);
            }
        }
    }

    fn call(&self, h: &mut StableHasher, call: &Call<Pooled>) {
        self.list(h, call.dsts);
        match call.callee {
            Callee::Static(sym) => {
                h.write(&0u8);
                self.sym(h, sym);
            }
            Callee::Virtual { receiver, selector } => {
                h.write(&1u8);
                value(h, receiver);
                self.sym(h, selector);
            }
            Callee::Value(v) => {
                h.write(&2u8);
                value(h, v);
            }
            Callee::Unknown(reason) => {
                h.write(&3u8);
                self.sym(h, reason);
            }
        }
        self.list(h, call.args);
        h.write(&call.site);
    }

    fn edge(&self, h: &mut StableHasher, edge: &Edge<Pooled>) {
        h.write(&edge.block.0);
        self.list(h, edge.args);
    }

    fn term(&self, h: &mut StableHasher, term: &Terminator<Pooled>) {
        match term {
            Terminator::Goto(edge) => {
                h.write(&0u8);
                self.edge(h, edge);
            }
            Terminator::Branch { cond, then, else_ } => {
                h.write(&1u8);
                value(h, *cond);
                self.edge(h, then);
                self.edge(h, else_);
            }
            Terminator::Switch { on, arms, default } => {
                h.write(&2u8);
                value(h, *on);
                h.write(&arms.len());
                for (c, edge) in arms {
                    self.constant(h, c);
                    self.edge(h, edge);
                }
                self.edge(h, default);
            }
            Terminator::Call { call, normal, unwind } => {
                h.write(&3u8);
                self.call(h, call);
                self.edge(h, normal);
                match unwind {
                    None => h.write(&0u8),
                    Some(edge) => {
                        h.write(&1u8);
                        self.edge(h, edge);
                    }
                }
            }
            Terminator::Return(vs) => {
                h.write(&4u8);
                self.list(h, *vs);
            }
            Terminator::Throw(v) => {
                h.write(&5u8);
                value(h, *v);
            }
            Terminator::Unreachable => h.write(&6u8),
        }
    }
}
