//! The inputs and queries an engine knows.

use std::any::TypeId;
use std::collections::HashMap;
use std::fmt;

use crate::table::{InputTable, QueryTable, Table};
use crate::{Input, Query};

type MakeTable = fn() -> Box<dyn Table>;

/// The inputs and queries of an engine. Each one gets a table in every workspace; using one
/// that is not registered panics.
///
/// ```
/// # use tx0_query::{Cx, Input, Query, Registry};
/// # struct Text;
/// # impl Input for Text { const NAME: &'static str = "text"; type Key = u32; type Value = String; }
/// # struct Length;
/// # impl Query for Length {
/// #     const NAME: &'static str = "length";
/// #     type Key = u32;
/// #     type Value = u64;
/// #     type Emit = ();
/// #     fn compute(cx: &Cx<'_>, key: &u32) -> u64 { cx.input::<Text>(key).map_or(0, |t| t.len() as u64) }
/// # }
/// let registry = Registry::new().input::<Text>().query::<Length>();
/// ```
#[derive(Default)]
pub struct Registry {
    tables: Vec<(&'static str, MakeTable)>,
    index: HashMap<TypeId, u32>,
}

impl fmt::Debug for Registry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.tables.iter().map(|(name, _)| name)).finish()
    }
}

impl Registry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn input<I: Input>(self) -> Self {
        self.add(TypeId::of::<InputTable<I>>(), I::NAME, || Box::new(InputTable::<I>::new()))
    }

    #[must_use]
    pub fn query<Q: Query>(self) -> Self {
        self.add(TypeId::of::<QueryTable<Q>>(), Q::NAME, || Box::new(QueryTable::<Q>::new()))
    }

    fn add(mut self, type_id: TypeId, name: &'static str, make: MakeTable) -> Self {
        if !self.index.contains_key(&type_id) {
            let index = u32::try_from(self.tables.len()).expect("fewer than 2^32 tables");
            self.tables.push((name, make));
            self.index.insert(type_id, index);
        }
        self
    }

    /// The index of the table of type `T`.
    pub(crate) fn index<T: 'static>(&self, name: &str) -> u32 {
        match self.index.get(&TypeId::of::<T>()) {
            Some(&index) => index,
            None => panic!("`{name}` is not registered"),
        }
    }

    pub(crate) fn tables(&self) -> Box<[Box<dyn Table>]> {
        self.tables.iter().map(|(_, make)| make()).collect()
    }
}
