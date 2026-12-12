//! What the composition of flow records across functions and files reads and finds.
//!
//! The records of a file say where input read in a function, its parameters and the results
//! of unresolved calls end up. [`crate::solve::findings`] follows them through the calls the
//! language pack can resolve, and reads every record through [`Env`], which lets the caller
//! record what the findings depend on.
//!
//! A flow starts in a function that reads input itself, such as a handler; functions that
//! only receive input through their parameters are reached from there, and so are the
//! results of callees that read input. A finding is reported at the sink if that is in the
//! same file as the start, else at the call in the start through which the input leaves
//! the file.

use std::sync::Arc;

use crate::record::FlowFn;

/// A function: a file and the index of its record in the file.
pub type Fid = (u32, u32);

/// What the composition reads.
pub trait Env {
    /// The record of a function.
    fn record(&mut self, f: Fid) -> Option<Arc<FlowFn>>;
    /// The functions a call of `from` with this target may reach. Nothing for a call the
    /// project does not define.
    fn resolve(&mut self, from: Fid, target: &str) -> Vec<Fid>;
    /// Identifies what the functions reachable from `file` and their call targets are
    /// derived from, if the environment can tell: the rules of all kinds then share one
    /// walk over them per file. The environment must have recorded the dependencies of the
    /// walk for the findings of every rule that shares it.
    fn walk(&mut self, file: u32) -> Option<[u64; 3]> {
        let _ = file;
        None
    }
    /// The summaries that the files of the same check have solved for `kind` with `options`,
    /// if the environment shares them, so that each function is solved once per check rather
    /// than once per file that reaches it.
    fn solved(
        &mut self,
        kind: crate::model::Kinds,
        options: Options,
    ) -> Option<std::sync::Arc<crate::solve::Solved>> {
        let _ = (kind, options);
        None
    }
    /// Counts `units` of work done for all files that share [`Env::solved`]: the size of
    /// each function solved for them, once.
    fn shared_work(&mut self, units: u64) {
        let _ = units;
    }
}

/// One step of a trace.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Hop {
    pub file: u32,
    pub anchor: u32,
    pub what: Step,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// Input is read here.
    Source,
    /// It is passed to the function with this key.
    Call(String),
    /// It comes back from the function with this key.
    Return(String),
    /// It reaches the sink with this callee.
    Sink(String),
}

/// A flow from input to a sink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    /// The anchor in the checked file where the finding is reported.
    pub anchor: u32,
    /// The callee of the sink.
    pub sink: String,
    /// From the input to the sink.
    pub trace: Vec<Hop>,
}

/// How the composition treats calls nobody knows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Follow values through calls that neither a model nor a record describes.
    pub through_unknown: bool,
    /// Start flows also in a function that calls a method on a value it holds whose result
    /// is input that the method reads itself, as `c.Param("code")` of a context type of the
    /// project that holds the request. Only for languages whose packs ask for it.
    pub held_readers: bool,
}
