//! Tables of inputs and memoized query results, and the dependencies between them.

mod input;
mod query;
mod storage;

use std::any::Any;
use std::sync::Arc;

use tx0_fingerprint::Fingerprint;

pub(crate) use input::InputTable;
pub(crate) use query::{Memo, QueryTable};

use crate::run::Run;
use crate::workspace::Stats;
use crate::{Durability, Revision};

const KEY_DOMAIN: &str = "tx0 query key v1";
const VALUE_DOMAIN: &str = "tx0 query value v1";
const EMITTED_DOMAIN: &str = "tx0 query emitted v1";

/// A key of one table: the index of the table in its workspace and the id of the key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct NodeId {
    pub(crate) table: u32,
    pub(crate) key: u32,
}

/// Which part of a query result was read.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Part {
    Value,
    Emitted,
}

/// One recorded read. A `Group` header is followed by the reads of one `get_all` call, in the
/// order of its keys.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Dep {
    Input(NodeId),
    Query(NodeId, Part),
    Group(u32),
}

/// What a workspace needs of a table without knowing its types.
pub(crate) trait Table: Send + Sync {
    /// Brings the key up to date and returns the revision in which `part` last changed, with
    /// the durability of the key.
    fn changed_at(&self, run: &Arc<Run>, node: NodeId, part: Part) -> (Revision, Durability);

    fn describe(&self, key: u32) -> String;

    /// Orders keys independently of the order in which they were first seen.
    fn stable_key(&self, key: u32) -> (&'static str, Fingerprint);

    /// A table with the same inputs and no memoized results.
    fn freeze(&self) -> Box<dyn Table>;

    fn add_stats(&self, stats: &mut Stats);

    fn reset_stats(&self);

    fn as_any(&self) -> &dyn Any;

    /// The number of slots that are being computed or verified.
    #[cfg(test)]
    fn running(&self) -> usize;
}
