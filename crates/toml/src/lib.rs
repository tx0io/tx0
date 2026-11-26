//! Strict TOML 1.0 reading, typed access to configuration and canonical writing.
//!
//! [`parse`] accepts exactly TOML 1.0.0: every rule about which tables may be defined where,
//! integers that fit in 64 bits, dates that exist, and strings without stray control
//! characters. It returns an [`Error`] with a line and column for everything else, never
//! panics, takes time linear in the input and limits nesting to [`MAX_DEPTH`].
//!
//! The [`Document`] it returns keeps keys in the order they were written and knows where each
//! value is, which makes for errors that point at the problem:
//!
//! ```
//! let doc = tx0_toml::parse("[package]\nname = \"tx0\"\nversion = 3\n").unwrap();
//! assert_eq!(doc.get_str("package.name").unwrap(), "tx0");
//!
//! let error = doc.get_str("package.version").unwrap_err();
//! assert_eq!(
//!     error.to_string(),
//!     "expected a string for `package.version`, found an integer at line 3, column 11",
//! );
//! ```
//!
//! [`write`] produces a canonical document whose bytes depend only on the table written,
//! for files that tools write and people review, such as lockfiles.

mod cursor;
mod datetime;
mod document;
mod error;
mod number;
mod position;
mod read;
mod tree;
mod value;
mod write;

pub use datetime::{Date, Datetime, Offset, Time};
pub use document::{Document, Entries, Item, Items};
pub use error::{Error, ErrorKind};
pub use position::Position;
pub use read::{MAX_DEPTH, parse, parse_bytes};
pub use value::{Table, Value};
pub use write::write;
