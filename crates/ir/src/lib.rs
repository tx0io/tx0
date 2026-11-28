//! The intermediate representation of function bodies, shared by all languages.
//!
//! Every function-like piece of code, a function, method, closure or module top level,
//! lowers into one [`Body`]: a control flow graph of basic blocks in SSA form.
//!
//! - **Locals are values.** Each [`ValueId`] is defined once. Where definitions meet,
//!   blocks take parameters and jumps pass arguments, in place of phi nodes.
//! - **Memory is explicit.** Fields, elements, globals and captured variables that are
//!   assigned after capture are [`Place`]s, read with [`Inst::Load`] and written with
//!   [`Inst::Store`]. They are not in SSA form.
//! - **Exceptional edges are explicit.** A call that has a handler to continue at when
//!   it throws ends its block, as a [`Terminator::Call`] with a normal and an
//!   exceptional successor; its results are defined at the start of the normal one. Other
//!   calls are instructions, [`Inst::Call`], and an exception from them leaves the body,
//!   as [`Terminator::Throw`] does, which is what Go panics lower to.
//! - **Everything has an origin.** Values, instructions and blocks carry the [`Span`]
//!   of the source they come from, so findings can point at code.
//! - **Keys are stable.** Functions are named by a [`FuncKey`], a path within a package.
//!   Symbols are numbered per body, and fingerprints use their text.
//! - **Bodies are flat.** A finished body keeps its instructions in one array, block after
//!   block, every list of values as a range of one pool of operands, and its places once
//!   each in a table, so instructions are small and a body is a few allocations. Front
//!   ends build instructions with their own lists, the [`Owned`] layout, which the builder
//!   moves into the [`Pooled`] layout of the body.
//! - **Unknown is explicit.** What a front end does not understand becomes
//!   [`OpKind::Opaque`] with the values it reads, and marks the body
//!   [`BodyFlags::OPAQUE`].
//!
//! A front end builds a body with a [`Builder`], which constructs SSA form on the way
//! from syntax, and can keep one builder for all bodies of a file. [`verify`] checks the invariants of a finished body, [`Dominators`]
//! answers dominance questions, [`Body::dump`] prints a stable text for snapshot tests,
//! and [`Body::fingerprint`] identifies a body by what it does, without positions.
//!
//! Generators, `await` and branch refinements, which the design of the IR foresees, are
//! not represented yet; they come with the languages that need them.

mod body;
mod builder;
mod dom;
mod dump;
mod hash;
mod verify;

pub use body::{
    Block, BlockId, Body, BodyFlags, BodyKind, Call, Callee, Capture, Constant, Def, Edge, EdgeKind, FuncKey,
    Inst, Layout, List, OpKind, Owned, Param, ParamKind, Place, PlaceId, Pooled, Span, Sym, Symbols,
    Terminator, ValueId, ValueInfo,
};
pub use builder::{BuildError, Builder, STEP_LIMIT, Var};
pub use dom::{Dominators, reverse_postorder};
pub use hash::BODY_DOMAIN;
pub use verify::{VerifyError, verify};
