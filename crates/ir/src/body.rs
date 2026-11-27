//! The data types of a body.

use std::fmt;

/// A basic block of a [`Body`]. Blocks of a finished body are numbered in reverse
/// postorder, so the entry block is `BlockId(0)` and every block comes after its immediate
/// dominator.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct BlockId(pub u32);

/// A value in SSA form. Values of a finished body are numbered in the order of their
/// definitions, block by block.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ValueId(pub u32);

/// A string of the body's symbol table: a function, field, global, type or intrinsic
/// name. Symbols are numbered per body; fingerprints and dumps use their text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Sym(pub u32);

impl BlockId {
    pub const ENTRY: Self = Self(0);

    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl ValueId {
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl Sym {
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "b{}", self.0)
    }
}

impl fmt::Display for ValueId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}", self.0)
    }
}

/// Byte offsets in the source file that a value or block comes from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    #[must_use]
    pub const fn new(start: u32, end: u32) -> Self {
        Self { start, end }
    }
}

/// The stable path of a function-like body: the package and the qualified name within it,
/// such as `http` and `Server.Serve`, with a suffix for anonymous bodies such as
/// `Server.Serve.func1`. It never contains numbers that depend on unrelated code.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct FuncKey {
    pub package: Box<str>,
    pub path: Box<str>,
}

impl fmt::Display for FuncKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.package.is_empty() {
            f.write_str(&self.path)
        } else {
            write!(f, "{}.{}", self.package, self.path)
        }
    }
}

/// What kind of code a body holds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BodyKind {
    Function,
    Method,
    Closure,
    ModuleInit,
    ClassInit,
    Generator,
    Async,
    AsyncGenerator,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ParamKind {
    Positional,
    Receiver,
    /// Takes the remaining arguments, as `...T` in Go or `*args` in Python.
    Rest,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Param {
    pub name: Sym,
    pub kind: ParamKind,
}

/// A variable of an enclosing body that a closure uses. A capture that is never assigned
/// after it is captured is passed by value; any other is a cell, a pointer to storage that
/// both bodies read and write through [`Place::Cell`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Capture {
    pub name: Sym,
    pub by_cell: bool,
}

/// Facts about a body as a whole, as a bit set.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct BodyFlags(pub u32);

impl BodyFlags {
    /// Some construct was not understood and lowered to [`OpKind::Opaque`] or
    /// [`Inst::Havoc`]. Analyses still run; rules that need every effect to be known
    /// skip such bodies.
    pub const OPAQUE: Self = Self(1);
    /// The source of the body has syntax errors.
    pub const SYNTAX_ERRORS: Self = Self(2);
    /// Calls in the body may continue at a handler: `defer` in Go, `try` elsewhere.
    pub const HAS_HANDLERS: Self = Self(4);

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

/// A constant value.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Constant {
    /// The value of a variable read before any assignment.
    Undef,
    /// `nil`, `null`, `None`.
    Null,
    Bool(bool),
    Int(i64),
    /// An integer or floating-point literal that is not an `i64`, as written.
    Number(Box<str>),
    /// The bytes of a string.
    Str(Box<[u8]>),
    /// The zero value of a type the lowering does not know, such as Go's `var t T`.
    Zero,
    /// A reference to a function, by its stable path.
    Func(Sym),
}

/// The operation of an [`Inst::Op`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum OpKind {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    AndNot,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Neg,
    Not,
    BitNot,
    /// A conversion to the named type.
    Convert(Sym),
    /// `a[low:high:max]`, with absent bounds left out of the arguments.
    Slice,
    /// The operand as the named type, failing at run time if it is not.
    TypeAssert(Sym),
    /// Whether the operand has the named type.
    TypeIs(Sym),
    /// A construct the lowering does not model, named by the kind of its syntax. Its
    /// arguments are the values it reads.
    Opaque(Sym),
}

impl OpKind {
    /// The name used in dumps, for operations that carry no symbol.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::Div => "div",
            Self::Rem => "rem",
            Self::And => "and",
            Self::Or => "or",
            Self::Xor => "xor",
            Self::Shl => "shl",
            Self::Shr => "shr",
            Self::AndNot => "andnot",
            Self::Eq => "eq",
            Self::Ne => "ne",
            Self::Lt => "lt",
            Self::Le => "le",
            Self::Gt => "gt",
            Self::Ge => "ge",
            Self::Neg => "neg",
            Self::Not => "not",
            Self::BitNot => "bitnot",
            Self::Convert(_) => "convert",
            Self::Slice => "slice",
            Self::TypeAssert(_) => "assert",
            Self::TypeIs(_) => "is",
            Self::Opaque(_) => "opaque",
        }
    }
}

/// A location in memory. Locals in SSA form are values; everything else is a place.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Place {
    /// A field of the value `base`, by name.
    Field { base: ValueId, field: Sym },
    /// An element of `base`; a key of `None` stands for any element.
    Index { base: ValueId, key: Option<ValueId> },
    /// A member of `base` chosen by a key that is not constant.
    Dynamic { base: ValueId, key: ValueId },
    /// A module or package variable, or a static field.
    Global(Sym),
    /// The storage of a captured variable that is assigned after it is captured, or
    /// whose address is taken.
    Cell(ValueId),
    /// What a pointer points to.
    Deref(ValueId),
}

impl Place {
    /// The values the place reads to find the location.
    pub fn uses(&self, mut f: impl FnMut(ValueId)) {
        match *self {
            Self::Field { base, .. } | Self::Index { base, key: None } => f(base),
            Self::Index { base, key: Some(key) } | Self::Dynamic { base, key } => {
                f(base);
                f(key);
            }
            Self::Global(_) => {}
            Self::Cell(value) | Self::Deref(value) => f(value),
        }
    }

    fn uses_mut(&mut self, mut f: impl FnMut(&mut ValueId)) {
        match self {
            Self::Field { base, .. } | Self::Index { base, key: None } => f(base),
            Self::Index { base, key: Some(key) } | Self::Dynamic { base, key } => {
                f(base);
                f(key);
            }
            Self::Global(_) => {}
            Self::Cell(value) | Self::Deref(value) => f(value),
        }
    }

    /// The value that must not be null for the access to succeed, if any.
    #[must_use]
    pub fn dereferenced(&self) -> Option<ValueId> {
        match *self {
            Self::Field { base, .. } | Self::Deref(base) => Some(base),
            _ => None,
        }
    }
}

/// An instruction that does not end its block.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Inst {
    Const {
        dst: ValueId,
        value: Constant,
    },
    Op {
        dst: ValueId,
        op: OpKind,
        args: Vec<ValueId>,
    },
    /// A fresh object, such as a composite literal, `new(T)` or a cell. `site` numbers the
    /// allocations of the body in source order.
    Alloc {
        dst: ValueId,
        ty: Option<Sym>,
        site: u32,
    },
    Load {
        dst: ValueId,
        place: Place,
    },
    Store {
        place: Place,
        value: ValueId,
    },
    /// A closure of the body `func`, with the values of its captures in the order of the
    /// closure's [`Body::captures`].
    MakeClosure {
        dst: ValueId,
        func: Sym,
        captures: Vec<ValueId>,
    },
    /// An operation of the language that the shared analyses know only by name and by
    /// the model a language pack gives for it, such as Go's `len` or `append`.
    Intrinsic {
        dst: Option<ValueId>,
        name: Sym,
        args: Vec<ValueId>,
    },
    /// Something may have changed every local and every place, as after `eval`.
    Havoc {
        reason: Sym,
    },
    /// A call that has no handler to continue at if it throws: an exception leaves the
    /// body. Calls with a handler are [`Terminator::Call`].
    Call(Call),
}

impl Inst {
    /// The values the instruction defines: none, one, or the results of a call.
    #[must_use]
    pub fn defs(&self) -> &[ValueId] {
        match self {
            Self::Const { dst, .. }
            | Self::Op { dst, .. }
            | Self::Alloc { dst, .. }
            | Self::Load { dst, .. }
            | Self::MakeClosure { dst, .. } => std::slice::from_ref(dst),
            Self::Intrinsic { dst, .. } => dst.as_slice(),
            Self::Call(call) => &call.dsts,
            Self::Store { .. } | Self::Havoc { .. } => &[],
        }
    }

    /// The value an instruction defines if it defines exactly one.
    #[must_use]
    pub fn def(&self) -> Option<ValueId> {
        match self.defs() {
            [dst] => Some(*dst),
            _ => None,
        }
    }

    /// Calls `f` with every value the instruction reads, in order.
    pub fn uses(&self, mut f: impl FnMut(ValueId)) {
        match self {
            Self::Const { .. } | Self::Alloc { .. } | Self::Havoc { .. } => {}
            Self::Op { args, .. } | Self::Intrinsic { args, .. } => args.iter().copied().for_each(f),
            Self::MakeClosure { captures, .. } => captures.iter().copied().for_each(f),
            Self::Load { place, .. } => place.uses(f),
            Self::Store { place, value } => {
                place.uses(&mut f);
                f(*value);
            }
            Self::Call(call) => call.uses(f),
        }
    }

    pub(crate) fn uses_mut(&mut self, mut f: impl FnMut(&mut ValueId)) {
        match self {
            Self::Const { .. } | Self::Alloc { .. } | Self::Havoc { .. } => {}
            Self::Op { args, .. } | Self::Intrinsic { args, .. } => args.iter_mut().for_each(f),
            Self::MakeClosure { captures, .. } => captures.iter_mut().for_each(f),
            Self::Load { place, .. } => place.uses_mut(f),
            Self::Store { place, value } => {
                place.uses_mut(&mut f);
                f(value);
            }
            Self::Call(call) => call.uses_mut(f),
        }
    }

    pub(crate) fn defs_mut(&mut self) -> &mut [ValueId] {
        match self {
            Self::Const { dst, .. }
            | Self::Op { dst, .. }
            | Self::Alloc { dst, .. }
            | Self::Load { dst, .. }
            | Self::MakeClosure { dst, .. } => std::slice::from_mut(dst),
            Self::Intrinsic { dst, .. } => dst.as_mut_slice(),
            Self::Call(call) => &mut call.dsts,
            Self::Store { .. } | Self::Havoc { .. } => &mut [],
        }
    }
}

/// A jump to a block with values for its parameters.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Edge {
    pub block: BlockId,
    pub args: Vec<ValueId>,
}

impl Edge {
    #[must_use]
    pub fn to(block: BlockId) -> Self {
        Self { block, args: Vec::new() }
    }
}

/// The function a call goes to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Callee {
    /// A function known by its stable path.
    Static(Sym),
    /// A method chosen at run time by the receiver, by name.
    Virtual { receiver: ValueId, selector: Sym },
    /// A closure or function value.
    Value(ValueId),
    /// Not known, for the reason given.
    Unknown(Sym),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Call {
    /// The results: defined by the instruction, or at the start of the normal successor
    /// of the terminator.
    pub dsts: Vec<ValueId>,
    pub callee: Callee,
    pub args: Vec<ValueId>,
    /// Numbers the calls of the body in source order.
    pub site: u32,
}

impl Call {
    /// The values the call reads: the callee, if it is a value, then the arguments.
    pub fn uses(&self, mut f: impl FnMut(ValueId)) {
        match self.callee {
            Callee::Virtual { receiver, .. } => f(receiver),
            Callee::Value(value) => f(value),
            Callee::Static(_) | Callee::Unknown(_) => {}
        }
        self.args.iter().copied().for_each(f);
    }

    fn uses_mut(&mut self, mut f: impl FnMut(&mut ValueId)) {
        match &mut self.callee {
            Callee::Virtual { receiver, .. } => f(receiver),
            Callee::Value(value) => f(value),
            Callee::Static(_) | Callee::Unknown(_) => {}
        }
        self.args.iter_mut().for_each(f);
    }
}

/// How a block ends.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Terminator {
    Goto(Edge),
    Branch {
        cond: ValueId,
        then: Edge,
        else_: Edge,
    },
    /// Jumps to the arm whose constant equals `on`, or to `default`.
    Switch {
        on: ValueId,
        arms: Vec<(Constant, Edge)>,
        default: Edge,
    },
    /// A call with a handler: if it throws, control continues at `unwind` with the thrown
    /// value as the first parameter of that block, which the edge does not pass. Without
    /// a handler, a call is an [`Inst::Call`]; a terminator without `unwind` is allowed
    /// and means the same.
    Call {
        call: Call,
        normal: Edge,
        unwind: Option<Edge>,
    },
    Return(Vec<ValueId>),
    /// Leaves the body with an exception, such as a Go panic.
    Throw(ValueId),
    Unreachable,
}

/// The edges of a terminator: a first edge, the arms of a switch, and a last edge.
type EdgeParts<'a> = (Option<&'a Edge>, Option<(&'a Edge, EdgeKind)>, &'a [(Constant, Edge)]);

/// Whether an edge is the exceptional successor of a call, whose target gets the thrown
/// value as an implicit first argument.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EdgeKind {
    Normal,
    Unwind,
}

impl Terminator {
    /// The values the terminator reads, apart from edge arguments.
    pub fn uses(&self, mut f: impl FnMut(ValueId)) {
        match self {
            Self::Goto(_) | Self::Unreachable => {}
            Self::Branch { cond, .. } => f(*cond),
            Self::Switch { on, .. } => f(*on),
            Self::Call { call, .. } => call.uses(f),
            Self::Return(values) => values.iter().copied().for_each(f),
            Self::Throw(value) => f(*value),
        }
    }

    pub(crate) fn uses_mut(&mut self, mut f: impl FnMut(&mut ValueId)) {
        match self {
            Self::Goto(_) | Self::Unreachable => {}
            Self::Branch { cond, .. } => f(cond),
            Self::Switch { on, .. } => f(on),
            Self::Call { call, .. } => call.uses_mut(f),
            Self::Return(values) => values.iter_mut().for_each(f),
            Self::Throw(value) => f(value),
        }
    }

    /// The outgoing edges, in a fixed order.
    pub fn edges(&self) -> impl Iterator<Item = (&Edge, EdgeKind)> {
        let (first, second, arms): EdgeParts<'_> = match self {
            Self::Goto(edge) => (Some(edge), None, &[]),
            Self::Branch { then, else_, .. } => (Some(then), Some((else_, EdgeKind::Normal)), &[]),
            Self::Switch { arms, default, .. } => (None, Some((default, EdgeKind::Normal)), arms),
            Self::Call { normal, unwind, .. } => {
                (Some(normal), unwind.as_ref().map(|u| (u, EdgeKind::Unwind)), &[])
            }
            Self::Return(_) | Self::Throw(_) | Self::Unreachable => (None, None, &[]),
        };
        first
            .map(|e| (e, EdgeKind::Normal))
            .into_iter()
            .chain(arms.iter().map(|(_, e)| (e, EdgeKind::Normal)))
            .chain(second)
    }

    /// Calls `f` with every outgoing edge, in the order of [`Terminator::edges`].
    pub(crate) fn for_each_edge_mut(&mut self, mut f: impl FnMut(&mut Edge, EdgeKind)) {
        match self {
            Self::Goto(edge) => f(edge, EdgeKind::Normal),
            Self::Branch { then, else_, .. } => {
                f(then, EdgeKind::Normal);
                f(else_, EdgeKind::Normal);
            }
            Self::Switch { arms, default, .. } => {
                for (_, edge) in arms {
                    f(edge, EdgeKind::Normal);
                }
                f(default, EdgeKind::Normal);
            }
            Self::Call { normal, unwind, .. } => {
                f(normal, EdgeKind::Normal);
                if let Some(unwind) = unwind {
                    f(unwind, EdgeKind::Unwind);
                }
            }
            Self::Return(_) | Self::Throw(_) | Self::Unreachable => {}
        }
    }

    /// The successor blocks, in the order of [`Terminator::edges`], with repetitions.
    pub fn successors(&self) -> impl Iterator<Item = BlockId> {
        self.edges().map(|(edge, _)| edge.block)
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Block {
    /// The values that incoming edges pass, in place of phi nodes.
    pub params: Vec<ValueId>,
    pub insts: Vec<Inst>,
    /// The source of each instruction.
    pub spans: Vec<Span>,
    pub term: Terminator,
    pub term_span: Span,
    pub span: Span,
}

/// Where a value is defined.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Def {
    /// The `index`th parameter of a block. Those of the entry block are the body's
    /// parameters, then its captures.
    Param { block: BlockId, index: u32 },
    /// The `index`th instruction of a block, as its `result`th result. Only calls have
    /// more than one.
    Inst { block: BlockId, index: u32, result: u32 },
    /// The `index`th result of the call that ends `block`, available in its normal
    /// successor.
    CallResult { block: BlockId, index: u32 },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ValueInfo {
    pub def: Def,
    pub span: Span,
    /// The source variable the value was first assigned to, for dumps and messages.
    pub name: Option<Sym>,
}

/// One function-like body: a control flow graph of basic blocks in SSA form.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Body {
    pub func: FuncKey,
    pub kind: BodyKind,
    pub params: Vec<Param>,
    pub captures: Vec<Capture>,
    pub blocks: Vec<Block>,
    pub values: Vec<ValueInfo>,
    pub symbols: Vec<Box<str>>,
    pub flags: BodyFlags,
    pub span: Span,
}

impl Body {
    #[must_use]
    pub fn block(&self, id: BlockId) -> &Block {
        &self.blocks[id.index()]
    }

    #[must_use]
    pub fn value(&self, id: ValueId) -> &ValueInfo {
        &self.values[id.index()]
    }

    #[must_use]
    pub fn symbol(&self, sym: Sym) -> &str {
        &self.symbols[sym.index()]
    }

    /// The symbol with the given text, if the body uses it.
    #[must_use]
    pub fn find_symbol(&self, text: &str) -> Option<Sym> {
        self.symbols.iter().position(|s| &**s == text).map(|i| Sym(u32::try_from(i).unwrap_or(u32::MAX)))
    }

    pub fn block_ids(&self) -> impl Iterator<Item = BlockId> + use<> {
        (0..u32::try_from(self.blocks.len()).unwrap_or(u32::MAX)).map(BlockId)
    }

    /// The instruction that defines a value, if an instruction does.
    #[must_use]
    pub fn def_inst(&self, value: ValueId) -> Option<&Inst> {
        match self.value(value).def {
            Def::Inst { block, index, .. } => Some(&self.block(block).insts[index as usize]),
            Def::Param { .. } | Def::CallResult { .. } => None,
        }
    }

    /// The constant a value is defined as, if it is.
    #[must_use]
    pub fn constant(&self, value: ValueId) -> Option<&Constant> {
        match self.def_inst(value) {
            Some(Inst::Const { value, .. }) => Some(value),
            _ => None,
        }
    }

    /// The predecessors of every block, with one entry per edge, in block order.
    #[must_use]
    pub fn predecessors(&self) -> Vec<Vec<BlockId>> {
        let mut preds = vec![Vec::new(); self.blocks.len()];
        for id in self.block_ids() {
            for succ in self.block(id).term.successors() {
                preds[succ.index()].push(id);
            }
        }
        preds
    }

    /// The number of times each value is read, counting edge arguments.
    #[must_use]
    pub fn use_counts(&self) -> Vec<u32> {
        let mut counts = vec![0u32; self.values.len()];
        let mut count = |v: ValueId| counts[v.index()] += 1;
        for block in &self.blocks {
            for inst in &block.insts {
                inst.uses(&mut count);
            }
            block.term.uses(&mut count);
            for (edge, _) in block.term.edges() {
                edge.args.iter().copied().for_each(&mut count);
            }
        }
        counts
    }
}
