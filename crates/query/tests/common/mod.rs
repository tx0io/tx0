//! Shorthands for tests that edit and read one workspace from one thread.

#![allow(dead_code, reason = "each test binary uses a different part")]

use std::sync::Arc;

use tx0_query::{
    Durability, Engine, EngineConfig, Input, Priority, Query, Registry, Revision, Stats, Workspace,
};

/// Thread counts every scenario runs with.
pub(crate) const THREADS: [usize; 4] = [1, 2, 7, 64];

pub(crate) struct Db {
    pub(crate) ws: Arc<Workspace>,
}

impl Db {
    pub(crate) fn new(threads: usize, registry: Registry) -> Self {
        Self::with_config(EngineConfig::with_threads(threads), registry)
    }

    pub(crate) fn with_config(config: EngineConfig, registry: Registry) -> Self {
        Self { ws: Engine::new(config, registry).workspace() }
    }

    pub(crate) fn set<I: Input>(&self, key: I::Key, value: I::Value, durability: Durability) -> Revision {
        let mut edit = self.ws.edit();
        edit.set::<I>(key, value, durability);
        edit.commit()
    }

    pub(crate) fn remove<I: Input>(&self, key: &I::Key) -> Revision {
        let mut edit = self.ws.edit();
        edit.remove::<I>(key);
        edit.commit()
    }

    pub(crate) fn get<Q: Query>(&self, key: &Q::Key) -> Arc<Q::Value> {
        self.ws
            .snapshot(Priority::Interactive)
            .run::<Q>(key)
            .expect("nothing edits this workspace concurrently")
    }

    pub(crate) fn emitted<Q: Query>(&self, key: &Q::Key) -> Arc<[Q::Emit]> {
        self.ws
            .snapshot(Priority::Interactive)
            .emitted::<Q>(key)
            .expect("nothing edits this workspace concurrently")
    }

    pub(crate) fn stats(&self) -> Stats {
        self.ws.stats()
    }

    pub(crate) fn reset_stats(&self) {
        self.ws.reset_stats();
    }

    pub(crate) fn revision(&self) -> Revision {
        self.ws.revision()
    }
}

/// The message of a panic payload.
pub(crate) fn message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_default()
}
