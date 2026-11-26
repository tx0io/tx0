//! Strict TOML 1.0 reading, typed access to configuration and canonical writing.
//!
//! [`parse`] accepts exactly TOML 1.0.0: every rule about which tables may be defined where,
//! integers that fit in 64 bits, dates that exist, and strings without stray control
//! characters. It returns an [`Error`] with a line and column for everything else, never
//! panics, takes time linear in the input and limits nesting to [`MAX_DEPTH`].
//!
//! The [`Document`] it returns keeps keys in the order they were written:
//!
//! ```
//! let doc = tx0_toml::parse("[package]\nname = \"tx0\"\n").unwrap();
//! let package = doc.table().get("package").and_then(|value| value.as_table()).unwrap();
//! assert_eq!(package.get("name").and_then(|value| value.as_str()), Some("tx0"));
//!
//! let error = tx0_toml::parse("[package]\n[package]\n").unwrap_err();
//! assert_eq!(error.to_string(), "table `package` is defined twice at line 2, column 1");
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
pub use document::Document;
pub use error::{Error, ErrorKind};
pub use position::Position;
pub use read::{MAX_DEPTH, parse, parse_bytes};
pub use value::{Table, Value};
pub use write::write;
