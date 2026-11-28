//! The data types of a body.

use std::fmt;
use std::hash::Hash;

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

/// A place of a finished body, by its position in [`Body::places`]. Equal places share
/// one id, so analyses of memory can index facts by place.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PlaceId(pub u32);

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

impl PlaceId {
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

/// A list of values in the operand pool of a body, [`Body::operands`], by position and
/// length.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct List {
    pub start: u32,
    pub len: u32,
}

impl List {
    pub const EMPTY: Self = Self { start: 0, len: 0 };

    #[must_use]
    pub const fn len(self) -> usize {
        self.len as usize
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    /// The positions of the list in its pool.
    #[must_use]
    pub const fn range(self) -> std::ops::Range<usize> {
        self.start as usize..self.start as usize + self.len as usize
    }
}

/// How instructions hold their lists of values and their places.
///
/// A front end builds instructions [`Owned`]: each list is a `Vec` and each place is
/// written out, as in `Inst::Op { dst, op, args: vec![a, b] }`. A finished [`Body`] holds
/// them [`Pooled`]: lists are ranges of one pool of operands per body, and places are ids
/// into one table of places per body, so a body is a few flat arrays rather than a vector
/// per instruction.
pub trait Layout: Copy + Eq + Hash + fmt::Debug + 'static {
    type List: Clone + PartialEq + Eq + Hash + fmt::Debug + Default;
    type Place: Copy + PartialEq + Eq + Hash + fmt::Debug;

    /// The values of a list, from the pool of operands if the layout has one.
    fn values<'a>(list: &'a Self::List, operands: &'a [ValueId]) -> &'a [ValueId];

    /// A place, from the table of places if the layout has one.
    fn place<'a>(place: &'a Self::Place, places: &'a [Place]) -> &'a Place;
}

/// Lists and places held by each instruction, as front ends build them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Owned;

/// Lists in the operand pool and places in the place table of a body, as a finished body
/// holds them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Pooled;

/// Lists in the operand pool of a builder and places written out, while a body is built.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub(crate) struct Staged;

impl Layout for Owned {
    type List = Vec<ValueId>;
    type Place = Place;

    fn values<'a>(list: &'a Vec<ValueId>, _: &'a [ValueId]) -> &'a [ValueId] {
        list
    }

    fn place<'a>(place: &'a Place, _: &'a [Place]) -> &'a Place {
        place
    }
}

impl Layout for Pooled {
    type List = List;
    type Place = PlaceId;

    fn values<'a>(list: &'a List, operands: &'a [ValueId]) -> &'a [ValueId] {
        &operands[list.range()]
    }

    fn place<'a>(place: &'a PlaceId, places: &'a [Place]) -> &'a Place {
        &places[place.index()]
    }
}

impl Layout for Staged {
    type List = List;
    type Place = Place;

    fn values<'a>(list: &'a List, operands: &'a [ValueId]) -> &'a [ValueId] {
        &operands[list.range()]
    }

    fn place<'a>(place: &'a Place, _: &'a [Place]) -> &'a Place {
        place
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

    pub(crate) fn uses_mut(&mut self, mut f: impl FnMut(&mut ValueId)) {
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

/// An instruction that does not end its block. Front ends build them [`Owned`]; a
/// finished body holds them [`Pooled`], read through [`Body::list`] and [`Body::place`].
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Inst<L: Layout = Owned> {
    Const {
        dst: ValueId,
        value: Constant,
    },
    Op {
        dst: ValueId,
        op: OpKind,
        args: L::List,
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
        place: L::Place,
    },
    Store {
        place: L::Place,
        value: ValueId,
    },
    /// A closure of the body `func`, with the values of its captures in the order of the
    /// closure's [`Body::captures`].
    MakeClosure {
        dst: ValueId,
        func: Sym,
        captures: L::List,
    },
    /// An operation of the language that the shared analyses know only by name and by
    /// the model a language pack gives for it, such as Go's `len` or `append`.
    Intrinsic {
        dst: Option<ValueId>,
        name: Sym,
        args: L::List,
    },
    /// Something may have changed every local and every place, as after `eval`.
    Havoc {
        reason: Sym,
    },
    /// A call that has no handler to continue at if it throws: an exception leaves the
    /// body. Calls with a handler are [`Terminator::Call`].
    Call(Call<L>),
}

impl<L: Layout> Inst<L> {
    /// The values the instruction defines, with lists in `operands`: none, one, or the
    /// results of a call.
    #[must_use]
    pub fn defs_in<'a>(&'a self, operands: &'a [ValueId]) -> &'a [ValueId] {
        match self {
            Self::Const { dst, .. }
            | Self::Op { dst, .. }
            | Self::Alloc { dst, .. }
            | Self::Load { dst, .. }
            | Self::MakeClosure { dst, .. } => std::slice::from_ref(dst),
            Self::Intrinsic { dst, .. } => dst.as_slice(),
            Self::Call(call) => L::values(&call.dsts, operands),
            Self::Store { .. } | Self::Havoc { .. } => &[],
        }
    }

    /// The value the instruction defines if it defines exactly one; calls with several
    /// results define none.
    #[must_use]
    pub fn single_def(&self) -> Option<ValueId> {
        match self {
            Self::Const { dst, .. }
            | Self::Op { dst, .. }
            | Self::Alloc { dst, .. }
            | Self::Load { dst, .. }
            | Self::MakeClosure { dst, .. } => Some(*dst),
            Self::Intrinsic { dst, .. } => *dst,
            Self::Call(_) | Self::Store { .. } | Self::Havoc { .. } => None,
        }
    }

    /// Calls `f` with every value the instruction reads, in order, with lists in
    /// `operands` and places in `places`.
    pub fn uses_in(&self, operands: &[ValueId], places: &[Place], mut f: impl FnMut(ValueId)) {
        match self {
            Self::Const { .. } | Self::Alloc { .. } | Self::Havoc { .. } => {}
            Self::Op { args, .. } | Self::Intrinsic { args, .. } => {
                L::values(args, operands).iter().copied().for_each(f);
            }
            Self::MakeClosure { captures, .. } => L::values(captures, operands).iter().copied().for_each(f),
            Self::Load { place, .. } => L::place(place, places).uses(f),
            Self::Store { place, value } => {
                L::place(place, places).uses(&mut f);
                f(*value);
            }
            Self::Call(call) => call.uses_in(operands, f),
        }
    }
}

impl Inst {
    /// The values the instruction defines: none, one, or the results of a call.
    #[must_use]
    pub fn defs(&self) -> &[ValueId] {
        self.defs_in(&[])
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
    pub fn uses(&self, f: impl FnMut(ValueId)) {
        self.uses_in(&[], &[], f);
    }
}

/// A jump to a block with values for its parameters.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Edge<L: Layout = Owned> {
    pub block: BlockId,
    pub args: L::List,
}

impl<L: Layout> Edge<L> {
    #[must_use]
    pub fn to(block: BlockId) -> Self {
        Self { block, args: L::List::default() }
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

impl Callee {
    /// The value the callee reads, if any.
    #[must_use]
    pub fn value(self) -> Option<ValueId> {
        match self {
            Self::Virtual { receiver, .. } => Some(receiver),
            Self::Value(value) => Some(value),
            Self::Static(_) | Self::Unknown(_) => None,
        }
    }

    pub(crate) fn value_mut(&mut self) -> Option<&mut ValueId> {
        match self {
            Self::Virtual { receiver, .. } => Some(receiver),
            Self::Value(value) => Some(value),
            Self::Static(_) | Self::Unknown(_) => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Call<L: Layout = Owned> {
    /// The results: defined by the instruction, or at the start of the normal successor
    /// of the terminator.
    pub dsts: L::List,
    pub callee: Callee,
    pub args: L::List,
    /// Numbers the calls of the body in source order.
    pub site: u32,
}

impl<L: Layout> Call<L> {
    /// The values the call reads, with lists in `operands`: the callee, if it is a value,
    /// then the arguments.
    pub fn uses_in(&self, operands: &[ValueId], mut f: impl FnMut(ValueId)) {
        if let Some(value) = self.callee.value() {
            f(value);
        }
        L::values(&self.args, operands).iter().copied().for_each(f);
    }
}

impl Call {
    /// The values the call reads: the callee, if it is a value, then the arguments.
    pub fn uses(&self, f: impl FnMut(ValueId)) {
        self.uses_in(&[], f);
    }
}

/// How a block ends.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Terminator<L: Layout = Owned> {
    Goto(Edge<L>),
    Branch {
        cond: ValueId,
        then: Edge<L>,
        else_: Edge<L>,
    },
    /// Jumps to the arm whose constant equals `on`, or to `default`.
    Switch {
        on: ValueId,
        arms: Vec<(Constant, Edge<L>)>,
        default: Edge<L>,
    },
    /// A call with a handler: if it throws, control continues at `unwind` with the thrown
    /// value as the first parameter of that block, which the edge does not pass. Without
    /// a handler, a call is an [`Inst::Call`]; a terminator without `unwind` is allowed
    /// and means the same.
    Call {
        call: Call<L>,
        normal: Edge<L>,
        unwind: Option<Edge<L>>,
    },
    Return(L::List),
    /// Leaves the body with an exception, such as a Go panic.
    Throw(ValueId),
    Unreachable,
}

/// The edges of a terminator: a first edge, the arms of a switch, and a last edge.
type EdgeParts<'a, L> = (Option<&'a Edge<L>>, Option<(&'a Edge<L>, EdgeKind)>, &'a [(Constant, Edge<L>)]);

/// Whether an edge is the exceptional successor of a call, whose target gets the thrown
/// value as an implicit first argument.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EdgeKind {
    Normal,
    Unwind,
}

impl<L: Layout> Terminator<L> {
    /// The values the terminator reads, apart from edge arguments, with lists in
    /// `operands`.
    pub fn uses_in(&self, operands: &[ValueId], mut f: impl FnMut(ValueId)) {
        match self {
            Self::Goto(_) | Self::Unreachable => {}
            Self::Branch { cond, .. } => f(*cond),
            Self::Switch { on, .. } => f(*on),
            Self::Call { call, .. } => call.uses_in(operands, f),
            Self::Return(values) => L::values(values, operands).iter().copied().for_each(f),
            Self::Throw(value) => f(*value),
        }
    }

    /// The outgoing edges, in a fixed order.
    pub fn edges(&self) -> impl Iterator<Item = (&Edge<L>, EdgeKind)> {
        let (first, second, arms): EdgeParts<'_, L> = match self {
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
    pub(crate) fn for_each_edge_mut(&mut self, mut f: impl FnMut(&mut Edge<L>, EdgeKind)) {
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

    /// The `index`th edge in the order of [`Terminator::edges`].
    #[must_use]
    pub fn edge(&self, index: usize) -> Option<(&Edge<L>, EdgeKind)> {
        match (self, index) {
            (Self::Goto(edge) | Self::Branch { then: edge, .. }, 0) => Some((edge, EdgeKind::Normal)),
            (Self::Branch { else_, .. }, 1) => Some((else_, EdgeKind::Normal)),
            (Self::Call { normal, .. }, 0) => Some((normal, EdgeKind::Normal)),
            (Self::Call { unwind, .. }, 1) => unwind.as_ref().map(|u| (u, EdgeKind::Unwind)),
            (Self::Switch { arms, default, .. }, i) => match arms.get(i) {
                Some((_, edge)) => Some((edge, EdgeKind::Normal)),
                None => (i == arms.len()).then_some((default, EdgeKind::Normal)),
            },
            _ => None,
        }
    }
}

impl Terminator {
    /// The values the terminator reads, apart from edge arguments.
    pub fn uses(&self, f: impl FnMut(ValueId)) {
        self.uses_in(&[], f);
    }
}

/// A block of a finished body. Its parameters are a list of [`Body::operands`] and its
/// instructions a range of [`Body::insts`]; [`Body::params`] and [`Body::insts_of`] read
/// them.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Block {
    /// The values that incoming edges pass, in place of phi nodes.
    pub params: List,
    /// The position of the first instruction in [`Body::insts`].
    pub first: u32,
    /// The number of instructions.
    pub len: u32,
    pub term: Terminator<Pooled>,
    pub term_span: Span,
    pub span: Span,
}

impl Block {
    /// The positions of the block's instructions in [`Body::insts`].
    #[must_use]
    pub const fn range(&self) -> std::ops::Range<usize> {
        self.first as usize..self.first as usize + self.len as usize
    }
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

/// The symbol table of a body: the texts of its symbols in one string.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Symbols {
    text: String,
    /// Where each symbol ends in `text`; it starts where the previous one ends.
    ends: Vec<u32>,
}

impl Symbols {
    /// A table of these texts, numbered in order.
    pub fn from_texts<'a>(texts: impl IntoIterator<Item = &'a str>) -> Self {
        let mut symbols = Self::default();
        for text in texts {
            symbols.push(text);
        }
        symbols
    }

    pub(crate) fn with_capacity(symbols: usize, bytes: usize) -> Self {
        Self { text: String::with_capacity(bytes), ends: Vec::with_capacity(symbols) }
    }

    pub(crate) fn push(&mut self, text: &str) {
        self.text.push_str(text);
        self.ends.push(u32::try_from(self.text.len()).expect("symbol tables are smaller than 4 GiB"));
    }

    #[must_use]
    pub fn get(&self, sym: Sym) -> &str {
        let end = self.ends[sym.index()] as usize;
        let start = if sym.0 == 0 { 0 } else { self.ends[sym.index() - 1] as usize };
        &self.text[start..end]
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// The texts in the order of their symbols.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        (0..self.ends.len()).map(|i| self.get(Sym(u32::try_from(i).unwrap_or(u32::MAX))))
    }
}

/// One function-like body: a control flow graph of basic blocks in SSA form.
///
/// The body is a handful of flat arrays: blocks, the instructions of all blocks in block
/// order with their spans, one pool of operands for every list of values, one table of
/// places, the values and the symbols.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Body {
    pub func: FuncKey,
    pub kind: BodyKind,
    pub params: Vec<Param>,
    pub captures: Vec<Capture>,
    pub blocks: Vec<Block>,
    /// The instructions of all blocks, block after block.
    pub insts: Vec<Inst<Pooled>>,
    /// The source of each instruction.
    pub spans: Vec<Span>,
    /// The values of every list: arguments, results, block parameters, edge arguments.
    pub operands: Vec<ValueId>,
    /// The places that loads and stores access, each once.
    pub places: Vec<Place>,
    pub values: Vec<ValueInfo>,
    pub symbols: Symbols,
    pub flags: BodyFlags,
    pub span: Span,
}

impl Body {
    #[must_use]
    pub fn block(&self, id: BlockId) -> &Block {
        &self.blocks[id.index()]
    }

    /// The instructions of a block.
    #[must_use]
    pub fn insts_of(&self, id: BlockId) -> &[Inst<Pooled>] {
        &self.insts[self.blocks[id.index()].range()]
    }

    /// The source of each instruction of a block.
    #[must_use]
    pub fn spans_of(&self, id: BlockId) -> &[Span] {
        &self.spans[self.blocks[id.index()].range()]
    }

    /// The parameters of a block.
    #[must_use]
    pub fn params_of(&self, id: BlockId) -> &[ValueId] {
        self.list(self.blocks[id.index()].params)
    }

    /// What an edge passes: each parameter of its target with the argument it gets, in
    /// order. The thrown value that an unwinding edge passes first is not an argument, so
    /// its parameter, the first of the target, is left out.
    pub fn bindings<'a>(
        &'a self,
        edge: &'a Edge<Pooled>,
        kind: EdgeKind,
    ) -> impl Iterator<Item = (ValueId, ValueId)> + 'a {
        let params = &self.params_of(edge.block)[usize::from(kind == EdgeKind::Unwind)..];
        params.iter().copied().zip(self.list(edge.args).iter().copied())
    }

    /// The values of a list of the body.
    #[must_use]
    pub fn list(&self, list: List) -> &[ValueId] {
        &self.operands[list.range()]
    }

    #[must_use]
    pub fn place(&self, place: PlaceId) -> &Place {
        &self.places[place.index()]
    }

    /// The values an instruction defines: none, one, or the results of a call.
    #[must_use]
    pub fn defs<'a>(&'a self, inst: &'a Inst<Pooled>) -> &'a [ValueId] {
        inst.defs_in(&self.operands)
    }

    /// Calls `f` with every value an instruction reads, in order.
    pub fn uses(&self, inst: &Inst<Pooled>, f: impl FnMut(ValueId)) {
        inst.uses_in(&self.operands, &self.places, f);
    }

    /// Calls `f` with every value a terminator reads, apart from edge arguments.
    pub fn term_uses(&self, term: &Terminator<Pooled>, f: impl FnMut(ValueId)) {
        term.uses_in(&self.operands, f);
    }

    #[must_use]
    pub fn value(&self, id: ValueId) -> &ValueInfo {
        &self.values[id.index()]
    }

    #[must_use]
    pub fn symbol(&self, sym: Sym) -> &str {
        self.symbols.get(sym)
    }

    /// The symbol with the given text, if the body uses it.
    #[must_use]
    pub fn find_symbol(&self, text: &str) -> Option<Sym> {
        self.symbols.iter().position(|s| s == text).map(|i| Sym(u32::try_from(i).unwrap_or(u32::MAX)))
    }

    pub fn block_ids(&self) -> impl Iterator<Item = BlockId> + use<> {
        (0..u32::try_from(self.blocks.len()).unwrap_or(u32::MAX)).map(BlockId)
    }

    /// The instruction that defines a value, if an instruction does.
    #[must_use]
    pub fn def_inst(&self, value: ValueId) -> Option<&Inst<Pooled>> {
        match self.value(value).def {
            Def::Inst { block, index, .. } => {
                Some(&self.insts[self.block(block).first as usize + index as usize])
            }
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
            for inst in &self.insts[block.range()] {
                self.uses(inst, &mut count);
            }
            self.term_uses(&block.term, &mut count);
            for (edge, _) in block.term.edges() {
                self.list(edge.args).iter().copied().for_each(&mut count);
            }
        }
        counts
    }
}
