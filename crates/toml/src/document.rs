//! A parsed document and where its values are.

use crate::{Position, Table, Value};

/// A parsed document: its top-level table and where each value is in the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    /// Always a table.
    root: Value,
    mark: Mark,
}

/// The positions of a value and of everything inside it. The children of a table or array
/// correspond one to one with its entries or elements, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mark {
    pub(crate) at: Position,
    pub(crate) children: Vec<Mark>,
}

impl Mark {
    pub(crate) fn leaf(at: Position) -> Self {
        Self { at, children: Vec::new() }
    }
}

impl Document {
    pub(crate) fn new(table: Table, mark: Mark) -> Self {
        Self { root: Value::Table(table), mark }
    }

    #[must_use]
    pub fn table(&self) -> &Table {
        match &self.root {
            Value::Table(table) => table,
            _ => unreachable!("the root of a document is a table"),
        }
    }

    #[must_use]
    pub fn into_table(self) -> Table {
        match self.root {
            Value::Table(table) => table,
            _ => unreachable!("the root of a document is a table"),
        }
    }
}
