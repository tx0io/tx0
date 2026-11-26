//! JSON-RPC 2.0 messages and the two framings they travel in.
//!
//! Language servers frame each message with a `Content-Length` header; tool servers on
//! standard input and output write one message per line. Both are here, together with the
//! message types and the standard error codes. Batches are not supported, since neither
//! protocol uses them.

mod frame;
mod message;

pub use frame::{HeaderReader, LineReader, MAX_MESSAGE, write_header_framed, write_line_framed};
pub use message::{Error, Id, Message, codes};
