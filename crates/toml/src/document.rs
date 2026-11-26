//! Reading configuration out of a document, with errors that say what and where.
//!
//! An [`Item`] is a value together with its place: its position in the text and the path that
//! leads to it. Paths are written as in TOML, keys separated by dots and quoted where they
//! are not bare, with `[n]` to index arrays: `target."cfg(unix)".dependencies.libc.features[0]`.

use std::fmt::Write as _;
use std::slice;

use crate::cursor::Cursor;
use crate::value::indefinite;
use crate::write::key as write_key;
use crate::{Datetime, Error, ErrorKind, Position, Table, Value};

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

    /// The top-level table as an item, to start lookups from.
    #[must_use]
    pub fn root(&self) -> Item<'_> {
        Item { value: &self.root, mark: &self.mark, path: String::new() }
    }

    /// See [`Item::get`].
    ///
    /// # Errors
    ///
    /// As [`Item::get`].
    pub fn get(&self, path: &str) -> Result<Item<'_>, Error> {
        self.root().get(path)
    }

    /// See [`Item::optional`].
    ///
    /// # Errors
    ///
    /// As [`Item::optional`].
    pub fn optional(&self, path: &str) -> Result<Option<Item<'_>>, Error> {
        self.root().optional(path)
    }

    /// The string at `path`.
    ///
    /// # Errors
    ///
    /// If there is no value at `path`, or it is not a string.
    pub fn get_str(&self, path: &str) -> Result<&str, Error> {
        self.get(path)?.as_str()
    }

    /// The integer at `path`.
    ///
    /// # Errors
    ///
    /// If there is no value at `path`, or it is not an integer.
    pub fn get_integer(&self, path: &str) -> Result<i64, Error> {
        self.get(path)?.as_integer()
    }

    /// The boolean at `path`.
    ///
    /// # Errors
    ///
    /// If there is no value at `path`, or it is not a boolean.
    pub fn get_bool(&self, path: &str) -> Result<bool, Error> {
        self.get(path)?.as_bool()
    }

    /// The elements of the array at `path`.
    ///
    /// # Errors
    ///
    /// If there is no value at `path`, or it is not an array.
    pub fn get_array(&self, path: &str) -> Result<Items<'_>, Error> {
        self.get(path)?.items()
    }

    /// The entries of the table at `path`.
    ///
    /// # Errors
    ///
    /// If there is no value at `path`, or it is not a table.
    pub fn get_table(&self, path: &str) -> Result<Entries<'_>, Error> {
        self.get(path)?.entries()
    }
}

/// A value of a document, with where it is and how it was reached.
#[derive(Clone, Debug)]
pub struct Item<'a> {
    value: &'a Value,
    mark: &'a Mark,
    path: String,
}

/// One step of a path.
enum Step {
    Key(String),
    Index(usize),
}

fn key_path(parent: &str, key: &str) -> String {
    let mut path = parent.to_owned();
    if !path.is_empty() {
        path.push('.');
    }
    write_key(&mut path, key);
    path
}

fn index_path(parent: &str, index: usize) -> String {
    let mut path = parent.to_owned();
    let _ = write!(path, "[{index}]");
    path
}

/// The steps of `path`. An empty path has none.
fn steps(path: &str) -> Result<Vec<Step>, Error> {
    let invalid =
        |message: &str| Error::new(ErrorKind::InvalidPath, None, format!("invalid path `{path}`: {message}"));
    let mut steps = Vec::new();
    if path.is_empty() {
        return Ok(steps);
    }
    let mut cursor = Cursor::new(path);
    loop {
        cursor.spaces();
        steps.push(Step::Key(cursor.simple_key().map_err(|fault| invalid(&fault.message))?));
        cursor.spaces();
        while cursor.eat(b'[') {
            let start = cursor.at;
            while cursor.peek().is_some_and(|b| b.is_ascii_digit()) {
                cursor.at += 1;
            }
            let index = path.get(start..cursor.at).and_then(|digits| digits.parse().ok());
            match index {
                Some(index) if cursor.eat(b']') => steps.push(Step::Index(index)),
                _ => return Err(invalid("expected an index such as `[0]`")),
            }
            cursor.spaces();
        }
        if cursor.at_end() {
            return Ok(steps);
        }
        if !cursor.eat(b'.') {
            return Err(invalid(&cursor.unexpected("`.`, `[` or the end of the path").message));
        }
    }
}

impl<'a> Item<'a> {
    #[must_use]
    pub fn value(&self) -> &'a Value {
        self.value
    }

    /// Where the value starts. For a table defined by a header, this is the header.
    #[must_use]
    pub fn position(&self) -> Position {
        self.mark.at
    }

    /// The path from the top level to this value, empty for the top level itself.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The value at `path` below this one.
    ///
    /// # Errors
    ///
    /// With [`ErrorKind::Missing`] if a key or index on the way does not exist, with
    /// [`ErrorKind::WrongType`] if a value on the way is not the table or array that the path
    /// needs, and with [`ErrorKind::InvalidPath`] if `path` cannot be read.
    pub fn get(&self, path: &str) -> Result<Item<'a>, Error> {
        self.walk(path)?
    }

    /// The value at `path` below this one, or `None` if it does not exist.
    ///
    /// # Errors
    ///
    /// As [`Item::get`], except that a missing key or index is not an error.
    pub fn optional(&self, path: &str) -> Result<Option<Item<'a>>, Error> {
        Ok(self.walk(path)?.ok())
    }

    /// Follows `path`. The inner result holds the error for a missing key or index.
    fn walk(&self, path: &str) -> Result<Result<Item<'a>, Error>, Error> {
        let mut item = self.clone();
        for step in steps(path)? {
            let next = match &step {
                Step::Key(key) => {
                    let table = item.as_table()?;
                    table.index_of(key).map(|i| (i, &table.entries()[i].1, key_path(&item.path, key)))
                }
                Step::Index(index) => {
                    let elements = item.as_array()?;
                    elements.get(*index).map(|value| (*index, value, index_path(&item.path, *index)))
                }
            };
            item = match next {
                Some((i, value, path)) => Item { value, mark: &item.mark.children[i], path },
                None => return Ok(Err(item.missing(&step))),
            };
        }
        Ok(Ok(item))
    }

    fn missing(&self, step: &Step) -> Error {
        let (message, position) = match step {
            Step::Key(key) if self.path.is_empty() => (format!("missing key `{}`", key_path("", key)), None),
            Step::Key(key) => {
                (format!("missing key `{}` in `{}`", key_path("", key), self.path), Some(self.mark.at))
            }
            Step::Index(index) => {
                let len = self.value.as_array().map_or(0, <[Value]>::len);
                (format!("`{}` has no element [{index}], only {len}", self.path), Some(self.mark.at))
            }
        };
        Error::new(ErrorKind::Missing, position, message)
    }

    fn wrong_type(&self, expected: &str) -> Error {
        let path = if self.path.is_empty() { "the document".to_owned() } else { format!("`{}`", self.path) };
        let message = format!(
            "expected {} for {path}, found {}",
            indefinite(expected),
            indefinite(self.value.type_name())
        );
        Error::new(ErrorKind::WrongType, Some(self.mark.at), message)
    }

    /// # Errors
    ///
    /// If the value is not a string.
    pub fn as_str(&self) -> Result<&'a str, Error> {
        self.value.as_str().ok_or_else(|| self.wrong_type("string"))
    }

    /// # Errors
    ///
    /// If the value is not an integer.
    pub fn as_integer(&self) -> Result<i64, Error> {
        self.value.as_integer().ok_or_else(|| self.wrong_type("integer"))
    }

    /// The integer, converted to `T`, as in `item.as_int::<u16>()` for a port.
    ///
    /// # Errors
    ///
    /// If the value is not an integer or does not fit in `T`.
    pub fn as_int<T: TryFrom<i64>>(&self) -> Result<T, Error> {
        let n = self.as_integer()?;
        T::try_from(n).map_err(|_| {
            let message = format!(
                "expected an integer that fits in {} for `{}`, found {n}",
                std::any::type_name::<T>(),
                self.path
            );
            Error::new(ErrorKind::OutOfRange, Some(self.mark.at), message)
        })
    }

    /// # Errors
    ///
    /// If the value is not a float. Integers are not floats.
    pub fn as_float(&self) -> Result<f64, Error> {
        self.value.as_float().ok_or_else(|| self.wrong_type("float"))
    }

    /// # Errors
    ///
    /// If the value is not a boolean.
    pub fn as_bool(&self) -> Result<bool, Error> {
        self.value.as_bool().ok_or_else(|| self.wrong_type("boolean"))
    }

    /// # Errors
    ///
    /// If the value is not a date-time of any of the four kinds.
    pub fn as_datetime(&self) -> Result<Datetime, Error> {
        self.value.as_datetime().ok_or_else(|| self.wrong_type("date-time"))
    }

    /// # Errors
    ///
    /// If the value is not an array.
    pub fn as_array(&self) -> Result<&'a [Value], Error> {
        self.value.as_array().ok_or_else(|| self.wrong_type("array"))
    }

    /// # Errors
    ///
    /// If the value is not a table.
    pub fn as_table(&self) -> Result<&'a Table, Error> {
        self.value.as_table().ok_or_else(|| self.wrong_type("table"))
    }

    /// The elements of the array, as items.
    ///
    /// # Errors
    ///
    /// If the value is not an array.
    pub fn items(&self) -> Result<Items<'a>, Error> {
        let elements = self.as_array()?;
        Ok(Items { inner: elements.iter().zip(&self.mark.children).enumerate(), path: self.path.clone() })
    }

    /// The entries of the table in document order, as keys and items.
    ///
    /// # Errors
    ///
    /// If the value is not a table.
    pub fn entries(&self) -> Result<Entries<'a>, Error> {
        let table = self.as_table()?;
        Ok(Entries { inner: table.entries().iter().zip(&self.mark.children), path: self.path.clone() })
    }

    /// The string at `path` below this value.
    ///
    /// # Errors
    ///
    /// If there is no value at `path`, or it is not a string.
    pub fn get_str(&self, path: &str) -> Result<&'a str, Error> {
        self.get(path)?.as_str()
    }

    /// The integer at `path` below this value.
    ///
    /// # Errors
    ///
    /// If there is no value at `path`, or it is not an integer.
    pub fn get_integer(&self, path: &str) -> Result<i64, Error> {
        self.get(path)?.as_integer()
    }

    /// The boolean at `path` below this value.
    ///
    /// # Errors
    ///
    /// If there is no value at `path`, or it is not a boolean.
    pub fn get_bool(&self, path: &str) -> Result<bool, Error> {
        self.get(path)?.as_bool()
    }

    /// The elements of the array at `path` below this value.
    ///
    /// # Errors
    ///
    /// If there is no value at `path`, or it is not an array.
    pub fn get_array(&self, path: &str) -> Result<Items<'a>, Error> {
        self.get(path)?.items()
    }

    /// The entries of the table at `path` below this value.
    ///
    /// # Errors
    ///
    /// If there is no value at `path`, or it is not a table.
    pub fn get_table(&self, path: &str) -> Result<Entries<'a>, Error> {
        self.get(path)?.entries()
    }
}

/// The elements of an array, from [`Item::items`].
#[derive(Clone, Debug)]
pub struct Items<'a> {
    inner: std::iter::Enumerate<std::iter::Zip<slice::Iter<'a, Value>, slice::Iter<'a, Mark>>>,
    path: String,
}

impl<'a> Iterator for Items<'a> {
    type Item = Item<'a>;

    fn next(&mut self) -> Option<Item<'a>> {
        let (index, (value, mark)) = self.inner.next()?;
        Some(Item { value, mark, path: index_path(&self.path, index) })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl ExactSizeIterator for Items<'_> {}

/// The entries of a table, from [`Item::entries`].
#[derive(Clone, Debug)]
pub struct Entries<'a> {
    inner: std::iter::Zip<slice::Iter<'a, (String, Value)>, slice::Iter<'a, Mark>>,
    path: String,
}

impl<'a> Iterator for Entries<'a> {
    type Item = (&'a str, Item<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        let ((key, value), mark) = self.inner.next()?;
        Some((key, Item { value, mark, path: key_path(&self.path, key) }))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl ExactSizeIterator for Entries<'_> {}
