//! Taint analysis over the shared IR: input that reaches a sink without being made safe.
//!
//! The analysis has three parts, each usable on its own:
//!
//! - [`model`]: sources, sinks, sanitizers, guards and propagators of libraries, as rows
//!   of text that language packs ship per language and library;
//! - [`flow`]: per body, a [`FlowFn`] record of where its origins (input it reads, its
//!   parameters, the results of calls no model describes) end up, computed from the IR and
//!   the models alone, so it can be cached with the file it comes from;
//! - [`eval`]: the composition of records across calls, in the second phase of a check,
//!   where calls resolve to functions of other files and every record read is a dependency
//!   of the findings;
//! - [`rule`]: storing records in the project summary and the rules of the second phase.
//!
//! A record changes only when what callers can observe changes, so an edit inside a
//! function that does not change its flows re-checks no other file.

pub mod eval;
pub mod flow;
pub mod model;
pub mod record;
pub mod rule;

pub use eval::{Env, Fid, Flow, Hop, Options, Step, findings};
pub use flow::{Lang, Spans, Target, analyze, display, fixed_kinds};
pub use model::{Kinds, ModelError, Models};
pub use record::{CallRec, FlowFn, Origin, SinkRec, Tok, UNKNOWN};
pub use rule::{Resolve, TaintRule, add_flows, add_flows_aliased};
