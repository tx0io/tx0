//! Findings, fixes, positions and their output formats.
//!
//! A [`Finding`] points at a byte range of a file, says what is wrong, and may carry a
//! [`Fix`]. Positions are kept as byte offsets everywhere and converted to lines and columns
//! only for output, by a [`LineIndex`]. Output formats are written without outside
//! libraries: a human format with source excerpts, a compact format for coding agents,
//! JSON lines, and SARIF for code scanning services. Findings are named by short ids
//! ([`finding_ids`]) and fixes are shown as unified diffs ([`unified_diff`]).

mod agent;
mod diff;
mod edit;
mod finding;
mod id;
mod internal;
mod line_index;
mod render;
mod secret;
pub mod suppress;
mod terminal;

pub use agent::{
    AgentRefs, AgentReport, Gone, Status, Summary, agent, agent_finding, source_line, write_agent,
};
pub use diff::{edit_hunks, edit_hunks_indexed, unified_diff};
pub use edit::{EditError, apply_edits};
pub use finding::{
    Applicability, Edit, Finding, Fix, IDENTITY_VERSION, IdentityParts, Label, Severity, Span, identity,
    sort_findings,
};
pub use id::{
    ALPHABET, BODY_LENGTH, ID_LENGTH, IdError, MIN_PREFIX, PATH_SYMBOLS, finding_ids, id_hash, id_key,
    ids_of_hashes, is_well_formed, resolve_id, resolve_id_in,
};
pub use internal::{INTERNAL_RULE, failure_message, panic_text};
pub use line_index::{LineIndex, Position, positions_of};
pub use render::{
    JSON_LINE_GUESS, Positions, RuleMeta, SourceTexts, Sources, human, json_lines, offsets_of, sarif,
    write_human, write_json_lines, write_sarif, write_sarif_noting,
};
pub use secret::{SECRET_RULES, covers_secret, mask, mask_secrets, mask_spans};
pub use terminal::{Look, Paint, link, paint, symbol, terminal, uri_path, write_terminal};
