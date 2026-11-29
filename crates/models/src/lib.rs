//! Library models: what calls into code that is not analysed do, as rows of text compiled
//! into packs of summaries.
//!
//! A model file starts with a header and lists rows, one per line; `#` starts a comment and
//! a line that starts with white space continues the row above:
//!
//! ```text
//! package jdk-models 21.0.1
//! lang java
//! provenance generated          # rows below: generated, written (the default) or verified
//!
//! nullable   java.util.Map.get                 return   unless=arg0 == null
//! nonnull    java.util.Objects.requireNonNull  return   ensures=arg0 != null  throws-if=arg0 == null
//! resource   java.io.FileInputStream.<init>    return   acquire=file
//! resource   java.io.BufferedReader.<init>/1   arg0     takes=file
//! resource   java.io.Closeable.close           receiver release=file  subtypes
//! range      java.lang.String.length           return   [0, 2147483647]
//! pure       java.lang.String.*                except=getBytes,intern
//! lock       java.util.concurrent.locks.Lock.lock    receiver acquire
//! protocol   javax.crypto.Cipher  states: New Init Done  start: New  new: getInstance
//!            New -init*-> Init   Init -update*|doFinal*-> Init   error: New -update*|doFinal*->
//! spec       java.util.List.get   pre: arg0 >= 0 && arg0 < len(receiver)  post: ret=elem(receiver)
//!            latent=OutOfBounds when: arg0 < 0 || arg0 >= len(receiver)
//! sink       java.sql.Statement.executeQuery   arg0     sql     # taint rows, see [`taint`]
//! ```
//!
//! Selectors are those of the [`taint`] rows (`owner.method`, a `*` owner, a method prefix
//! ending in `*`, `/n` for an arity, `<init>` for constructors). Access paths and atoms are
//! described in the `atom` module: `arg0`, `receiver.next`, `arg1 in [0, 9]`,
//! `len(arg0) > 0`, `state(receiver) == Init`.
//!
//! [`compile`] reads the rows, checks their selectors against the library through a
//! [`Resolver`] (a row for a method the library does not have is an error), turns the rows
//! of each selector into one [`Summary`], the type the analyses produce for code they see,
//! and writes a [`ModelPack`]: sorted tables that are read in place from a file or a map.
//! Hand-written rows replace generated rows of the same kind for the same selector. Taint
//! rows also become taint transfers of the summary where they hold without conditions,
//! and are kept as rows, so [`ModelPack::taint_models`] gives back what
//! [`taint::Models::parse`] reads from the files.
//!
//! [`from_signatures`] generates rows from the signatures of a library (resources from
//! `AutoCloseable`, nullness from annotations and `Optional` results).
//!
//! [`Summary`]: tx0_summary::Summary

mod atom;
mod compile;
mod generate;
mod pack;
mod rows;
pub mod taint;

#[cfg(test)]
mod tests;

pub use generate::{SigKind, SigMember, SigMemberKind, SigType, SignatureResolver, from_signatures};
pub use pack::{ModelEntry, ModelPack, PackError, func_selector};
pub use rows::{
    CompileError, Header, PostItem, Protocol, Provenance, ResourceOp, Row, Rule, Selector, Transition,
    expand_protocols, parse, render,
};

/// What a library says about a selector.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resolution {
    /// The library has it.
    Found,
    /// The library does not cover the owner; nothing is checked.
    Unchecked,
    /// The owner is in one of the library's packages, but the library has no such type.
    NoType,
    /// The library has the type, but no member that matches.
    NoMember,
}

/// Checks selectors against a library.
pub trait Resolver {
    fn resolve(&self, sel: &Selector) -> Resolution;
}

/// A resolver that checks nothing, for models of libraries without signatures.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnyLibrary;

impl Resolver for AnyLibrary {
    fn resolve(&self, _: &Selector) -> Resolution {
        Resolution::Unchecked
    }
}

/// Compiles one model file.
///
/// # Errors
///
/// The first row that cannot be read, or whose selector the library does not have.
pub fn compile(text: &str, resolver: &dyn Resolver) -> Result<ModelPack, CompileError> {
    compile_all(&[text], resolver)
}

/// Compiles model files together, in order, into one pack. The header is the first one
/// that names a package.
///
/// # Errors
///
/// As [`compile`], with the index of the file.
///
/// # Panics
///
/// Never: a pack just written opens.
pub fn compile_all(texts: &[&str], resolver: &dyn Resolver) -> Result<ModelPack, CompileError> {
    let mut header = Header::default();
    let mut rows = Vec::new();
    for (file, text) in texts.iter().enumerate() {
        let (h, mut r) = rows::parse(text, file)?;
        if header.package.is_empty() && !h.package.is_empty() {
            header = h;
        }
        // Protocols compile into one summary per method and state.
        let transitions = rows::expand_protocols(&r);
        r.extend(transitions);
        for row in &r {
            let Some(sel) = row.rule.selector() else { continue };
            let message = match resolver.resolve(&sel) {
                Resolution::Found | Resolution::Unchecked => continue,
                Resolution::NoType => format!("the library has no type `{}`", sel.owner),
                Resolution::NoMember => format!("the library has no member matching `{sel}`"),
            };
            return Err(CompileError { file, line: row.line, message });
        }
        rows.extend(r);
    }
    let taint_lines: Vec<String> = rows
        .iter()
        .filter_map(|r| match &r.rule {
            Rule::Taint(line) => Some(line.to_string()),
            _ => None,
        })
        .collect();
    let groups = compile::compile_rows(&rows);
    let bytes = pack::build(&header, &groups, &taint_lines);
    Ok(ModelPack::open(bytes).expect("a pack just written opens"))
}
