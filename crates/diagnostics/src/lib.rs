//! Findings, fixes, positions and their output formats.
//!
//! A [`Finding`] points at a byte range of a file, says what is wrong, and may carry a
//! [`Fix`]. Positions are kept as byte offsets everywhere and converted to lines and columns
//! only for output, by a [`LineIndex`]. Output formats are written without outside
//! libraries: a human format with source excerpts, JSON lines, and SARIF for code scanning
//! services.

mod edit;
mod finding;
mod line_index;
mod render;
pub mod suppress;

pub use edit::{EditError, apply_edits};
pub use finding::{Applicability, Edit, Finding, Fix, Label, Severity, Span, identity, sort_findings};
pub use line_index::{LineIndex, Position};
pub use render::{Sources, human, json_lines, sarif};
