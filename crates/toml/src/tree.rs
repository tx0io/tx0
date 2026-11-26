//! The tables of a document while it is read, and the rules for defining them.
//!
//! A table can come into being in several ways, and which may follow which is the subtle part
//! of TOML. Every table remembers how it was created:
//!
//! - `Implicit`: named as a parent in a header, as `a` in `[a.b]`. A later `[a]` may still
//!   define it, and dotted keys may add to it, which makes it `Dotted`.
//! - `Dotted`: created by a dotted key, as `a` in `a.b = 1`. Further dotted keys may add to
//!   it, and headers may define tables below it, but no header may define it.
//! - `Defined`: the root, a table with a header, an element of an array of tables, or an
//!   inline table being read. Only its own key/value pairs add to it.
//!
//! Dotted keys can only reach a `Dotted` table while the section that created it is being
//! read, because any later section would have to name it or a table on the way to it in a
//! header, and those are all `Dotted` or `Defined` by then.
//!
//! Arrays and inline tables written as values are complete once read. They are stored as
//! plain values, which nothing can extend.

use std::collections::HashMap;

use crate::document::Mark;
use crate::error::{Fault, Scan};
use crate::value::indefinite;
use crate::write::key as write_key;
use crate::{Document, ErrorKind, MAX_DEPTH, Position, Table, Value};

/// One part of a key, with where it is.
pub(crate) struct Part {
    pub(crate) name: String,
    pub(crate) offset: usize,
    pub(crate) position: Position,
}

/// A key: the tables on the way and the last part.
pub(crate) struct Key {
    pub(crate) parents: Vec<Part>,
    pub(crate) last: Part,
}

impl Key {
    /// The first `count` parts of the key, as they would be written.
    fn prefix(&self, count: usize) -> String {
        let mut out = String::new();
        for (i, part) in self.parents.iter().chain([&self.last]).take(count).enumerate() {
            if i > 0 {
                out.push('.');
            }
            write_key(&mut out, &part.name);
        }
        out
    }

    fn len(&self) -> usize {
        self.parents.len() + 1
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Implicit,
    Dotted,
    Defined,
}

/// The tables live in one list and refer to each other by index, so that the table being
/// filled can be held while its ancestors change.
pub(crate) struct Tree {
    tables: Vec<Node>,
}

struct Node {
    entries: Vec<(String, Slot)>,
    /// Keys to indices into `entries`. Only ever used for lookups, never iterated.
    index: HashMap<String, usize>,
    origin: Origin,
    at: Position,
    depth: usize,
}

enum Slot {
    Value(Value, Mark),
    Table(usize),
    /// An array of tables, never empty, and where its first header is.
    Tables(Vec<usize>, Position),
}

/// What a key refers to in a table, as far as defining things goes.
#[derive(Clone, Copy)]
enum Found {
    Table(usize),
    /// The last element of an array of tables.
    Element(usize),
    Value(&'static str),
}

pub(crate) const ROOT: usize = 0;

impl Node {
    fn new(origin: Origin, at: Position, depth: usize) -> Self {
        Self { entries: Vec::new(), index: HashMap::new(), origin, at, depth }
    }

    fn push(&mut self, name: &str, slot: Slot) {
        self.index.insert(name.to_owned(), self.entries.len());
        self.entries.push((name.to_owned(), slot));
    }
}

/// The type of a value, where tables can only be inline tables.
fn kind(value: &Value) -> &'static str {
    if matches!(value, Value::Table(_)) { "inline table" } else { value.type_name() }
}

fn redefinition(at: usize, message: String) -> Fault {
    Fault::new(ErrorKind::Redefinition, at, message)
}

pub(crate) fn too_deep(at: usize) -> Fault {
    Fault::new(ErrorKind::TooDeep, at, format!("tables and arrays are nested more than {MAX_DEPTH} deep"))
}

impl Tree {
    pub(crate) fn new() -> Self {
        Self { tables: vec![Node::new(Origin::Defined, Position::START, 0)] }
    }

    pub(crate) fn depth(&self, table: usize) -> usize {
        self.tables[table].depth
    }

    fn find(&self, table: usize, name: &str) -> Option<Found> {
        let node = &self.tables[table];
        let &i = node.index.get(name)?;
        Some(match &node.entries[i].1 {
            Slot::Table(id) => Found::Table(*id),
            // An array of tables is never empty.
            Slot::Tables(ids, _) => Found::Element(ids[ids.len() - 1]),
            Slot::Value(value, _) => Found::Value(kind(value)),
        })
    }

    /// Adds a new table to `parent`, under the name of `part`.
    fn add(&mut self, parent: usize, part: &Part, origin: Origin, at: Position) -> Scan<usize> {
        let depth = self.tables[parent].depth + 1;
        if depth > MAX_DEPTH {
            return Err(too_deep(part.offset));
        }
        let id = self.tables.len();
        self.tables.push(Node::new(origin, at, depth));
        self.tables[parent].push(&part.name, Slot::Table(id));
        Ok(id)
    }

    /// Follows the parents of a header's key from the root, creating tables that do not exist
    /// yet. Through an array of tables, the path leads into its last element.
    fn walk_header(&mut self, key: &Key) -> Scan<usize> {
        let mut table = ROOT;
        for (i, part) in key.parents.iter().enumerate() {
            table = match self.find(table, &part.name) {
                None => self.add(table, part, Origin::Implicit, part.position)?,
                Some(Found::Table(id) | Found::Element(id)) => id,
                Some(Found::Value(what)) => {
                    return Err(redefinition(
                        part.offset,
                        format!("`{}` is {}, not a table", key.prefix(i + 1), indefinite(what)),
                    ));
                }
            };
        }
        Ok(table)
    }

    /// `[key]`, found at `offset`: defines the table and returns it.
    pub(crate) fn header(&mut self, key: &Key, offset: usize, at: Position) -> Scan<usize> {
        let parent = self.walk_header(key)?;
        let message = match self.find(parent, &key.last.name) {
            None => return self.add(parent, &key.last, Origin::Defined, at),
            Some(Found::Table(id)) => match self.tables[id].origin {
                Origin::Implicit => {
                    let node = &mut self.tables[id];
                    node.origin = Origin::Defined;
                    node.at = at;
                    return Ok(id);
                }
                Origin::Defined => "is defined twice".to_owned(),
                Origin::Dotted => "is already defined by dotted keys".to_owned(),
            },
            Some(Found::Element(_)) => "is already an array of tables".to_owned(),
            Some(Found::Value(what)) => format!("is already {}", indefinite(what)),
        };
        Err(redefinition(offset, format!("table `{}` {message}", key.prefix(key.len()))))
    }

    /// `[[key]]`, found at `offset`: adds an element to the array and returns it.
    pub(crate) fn array_header(&mut self, key: &Key, offset: usize, at: Position) -> Scan<usize> {
        let parent = self.walk_header(key)?;
        let depth = self.tables[parent].depth + 2;
        if depth > MAX_DEPTH {
            return Err(too_deep(key.last.offset));
        }
        let id = self.tables.len();
        let node = &mut self.tables[parent];
        match node.index.get(&key.last.name).map(|&i| &mut node.entries[i].1) {
            None => node.push(&key.last.name, Slot::Tables(vec![id], at)),
            Some(Slot::Tables(ids, _)) => ids.push(id),
            Some(Slot::Table(_)) => {
                let message =
                    format!("`{}` is already a table, not an array of tables", key.prefix(key.len()));
                return Err(redefinition(offset, message));
            }
            Some(Slot::Value(value, _)) => {
                let what = indefinite(kind(value));
                let message =
                    format!("`{}` is already {what}, not an array of tables", key.prefix(key.len()));
                return Err(redefinition(offset, message));
            }
        }
        self.tables.push(Node::new(Origin::Defined, at, depth));
        Ok(id)
    }

    /// `key = value` in `table`.
    pub(crate) fn insert(&mut self, mut table: usize, key: &Key, value: Value, mark: Mark) -> Scan<()> {
        for (i, part) in key.parents.iter().enumerate() {
            let problem = match self.find(table, &part.name) {
                None => {
                    table = self.add(table, part, Origin::Dotted, part.position)?;
                    continue;
                }
                Some(Found::Table(id)) if self.tables[id].origin != Origin::Defined => {
                    self.tables[id].origin = Origin::Dotted;
                    table = id;
                    continue;
                }
                Some(Found::Table(_)) => "a table defined elsewhere".to_owned(),
                Some(Found::Element(_)) => "an array of tables".to_owned(),
                Some(Found::Value(what)) => indefinite(what),
            };
            let message = format!("dotted keys cannot add to `{}`, which is {problem}", key.prefix(i + 1));
            return Err(redefinition(part.offset, message));
        }
        let node = &mut self.tables[table];
        if node.index.contains_key(&key.last.name) {
            let message = format!("duplicate key `{}`", key.prefix(key.len()));
            return Err(Fault::new(ErrorKind::DuplicateKey, key.last.offset, message));
        }
        node.push(&key.last.name, Slot::Value(value, mark));
        Ok(())
    }

    /// Starts an inline table at `depth`, to be filled with [`Tree::insert`].
    pub(crate) fn open_inline(&mut self, depth: usize, at: Position) -> usize {
        self.tables.push(Node::new(Origin::Defined, at, depth));
        self.tables.len() - 1
    }

    /// Finishes the inline table `id` and returns it as a value. Every table created since it
    /// was opened belongs to it, so they are all dropped from the list.
    pub(crate) fn close_inline(&mut self, id: usize) -> (Value, Mark) {
        let (table, mark) = self.take(id);
        self.tables.truncate(id);
        (Value::Table(table), mark)
    }

    pub(crate) fn finish(mut self) -> Document {
        let (table, mark) = self.take(ROOT);
        Document::new(table, mark)
    }

    /// Moves table `id` and everything below it out of the list.
    fn take(&mut self, id: usize) -> (Table, Mark) {
        let node = &mut self.tables[id];
        let at = node.at;
        let slots = std::mem::take(&mut node.entries);
        let mut entries = Vec::with_capacity(slots.len());
        let mut marks = Vec::with_capacity(slots.len());
        for (key, slot) in slots {
            let (value, mark) = match slot {
                Slot::Value(value, mark) => (value, mark),
                Slot::Table(id) => {
                    let (table, mark) = self.take(id);
                    (Value::Table(table), mark)
                }
                Slot::Tables(ids, at) => {
                    let (tables, children) = ids
                        .into_iter()
                        .map(|id| {
                            let (table, mark) = self.take(id);
                            (Value::Table(table), mark)
                        })
                        .unzip();
                    (Value::Array(tables), Mark { at, children })
                }
            };
            entries.push((key, value));
            marks.push(mark);
        }
        (Table::from_distinct(entries), Mark { at, children: marks })
    }
}
