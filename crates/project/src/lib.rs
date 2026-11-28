//! Declarations of a whole project, and the second phase of rules that reads them.
//!
//! The rules of the first phase see one file. Many defects are only visible across files: a
//! class that does not implement an abstract method of a supertype declared elsewhere, a
//! call of a method its receiver's type does not have, an import of a name the other module
//! does not export. This crate provides what such rules need without giving up the
//! property that makes tx0 fast, that unchanged work is never repeated:
//!
//! 1. While a file is checked, its language pack extracts a [`Summary`] from the same tree:
//!    the declarations other files can see and the few uses that the second phase checks.
//!    A summary is cached by the content of its file, like the file's analysis.
//! 2. [`Project::new`] merges the summaries of a family of languages into a view: types by
//!    qualified name, resolved supertypes and subtypes, resolved imports, exports and
//!    importers of modules, cycles of imports.
//! 3. [`ProjectRule`]s run per file against the view. What they read is recorded with
//!    fingerprints, so an [`Outcome`] is reused until something it read changes.
//!
//! The view is language-neutral where it can be: Java resolves type names by packages and
//! imports, JavaScript and TypeScript by module paths. Go (packages and method sets),
//! Python (modules and classes) and C (headers and structs) fit the same records.

pub mod calls;
pub mod ecma;
mod encode;
pub mod java;
pub mod modules;
pub mod rule;
pub mod summary;
mod view;

#[cfg(test)]
mod tests;

pub use modules::ExportSet;
pub use rule::{
    Configured, DepKey, DepKind, DepMemo, Outcome, Pending, ProjectContext, ProjectRule, check_file, render,
    still_valid,
};
pub use summary::{Builder, Family, NONE, Summary};
pub use view::{Project, ProjectFile, Resolved, TypeId};

/// The version of the summary encoding, part of every cache key that holds a summary.
pub const ENCODING_VERSION: u32 = encode::VERSION;
