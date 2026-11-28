//! Rows derived from signatures, and selectors checked against them.
//!
//! A library model such as the JDK model of `tx0-project` is handed over as a list of
//! [`SigType`]s with erased, qualified type names. From it:
//!
//! - [`from_signatures`] writes generated rows: closing an `AutoCloseable` releases it,
//!   constructors of concrete closeable classes acquire one and take ownership of
//!   closeable arguments (wrapping streams), results annotated as nullable or non-null,
//!   and results of type `Optional`, which are never null;
//! - [`SignatureResolver`] checks the selectors of rows against the library, so a row for a
//!   method that does not exist (any more) is an error rather than a silent no-op.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::rows::{Header, Selector};
use crate::{Resolution, Resolver};

/// What a type declares.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SigKind {
    Class,
    Interface,
    Enum,
}

/// What a member is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SigMemberKind {
    Constructor,
    Method,
    Field,
    EnumConstant,
}

/// A type of a library, with erased, qualified names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SigType {
    /// As `java.util.Map.Entry`.
    pub name: String,
    pub kind: SigKind,
    pub is_abstract: bool,
    /// The superclass, if any, then the interfaces.
    pub supers: Vec<String>,
    pub members: Vec<SigMember>,
}

/// A member of a type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SigMember {
    pub name: String,
    pub kind: SigMemberKind,
    pub is_static: bool,
    pub varargs: bool,
    /// Erased parameter types.
    pub params: Vec<String>,
    /// The erased type of a field or the result of a method; `void` for constructors.
    pub ret: String,
    /// What an annotation says of the result: `Some(true)` nullable, `Some(false)` never
    /// null.
    pub nullable: Option<bool>,
}

const AUTO_CLOSEABLE: &str = "java.lang.AutoCloseable";
const RESOURCE_KIND: &str = "resource";

/// The types of a library by name.
#[derive(Debug)]
struct Index<'a> {
    by_name: HashMap<&'a str, &'a SigType>,
}

impl<'a> Index<'a> {
    fn new(types: &'a [SigType]) -> Self {
        Self { by_name: types.iter().map(|t| (t.name.as_str(), t)).collect() }
    }

    /// Whether `name` is `target` or has it among its supertypes, as far as the library
    /// declares them.
    fn is_subtype(&self, name: &str, target: &str) -> bool {
        let mut seen = HashSet::new();
        let mut stack = vec![name];
        while let Some(n) = stack.pop() {
            if n == target {
                return true;
            }
            if seen.insert(n)
                && let Some(t) = self.by_name.get(n)
            {
                stack.extend(t.supers.iter().map(String::as_str));
            }
        }
        false
    }

    /// The type and its supertypes, nearest first, each once.
    fn ancestry(&self, name: &'a str) -> Vec<&'a SigType> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut queue = std::collections::VecDeque::from([name]);
        while let Some(n) = queue.pop_front() {
            if !seen.insert(n) {
                continue;
            }
            if let Some(t) = self.by_name.get(n) {
                out.push(*t);
                queue.extend(t.supers.iter().map(String::as_str));
            }
        }
        out
    }
}

fn is_optional(ty: &str) -> bool {
    matches!(
        ty,
        "java.util.Optional"
            | "java.util.OptionalInt"
            | "java.util.OptionalLong"
            | "java.util.OptionalDouble"
    )
}

/// Writes the generated rows of a library, sorted by type and member, each once.
#[must_use]
pub fn from_signatures(header: &Header, types: &[SigType]) -> String {
    let index = Index::new(types);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# Generated from the signatures of {} {}; do not edit.",
        header.package, header.version
    );
    if !header.package.is_empty() {
        let _ = writeln!(out, "package {} {}", header.package, header.version);
    }
    if !header.lang.is_empty() {
        let _ = writeln!(out, "lang {}", header.lang);
    }
    out.push_str("provenance generated\n");
    let mut sorted: Vec<&SigType> = types.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    let mut rows: Vec<String> = Vec::new();
    for t in sorted {
        let closeable = index.is_subtype(&t.name, AUTO_CLOSEABLE);
        let concrete = t.kind == SigKind::Class && !t.is_abstract;
        let mut type_rows = Vec::new();
        for m in &t.members {
            let arity = m.params.len();
            match m.kind {
                SigMemberKind::Constructor if closeable && concrete && !m.varargs => {
                    let sel = format!("{}.<init>/{arity}", t.name);
                    type_rows.push(format!("resource {sel} return acquire={RESOURCE_KIND}"));
                    for (i, p) in m.params.iter().enumerate() {
                        if index.is_subtype(p, AUTO_CLOSEABLE) {
                            type_rows.push(format!("resource {sel} arg{i} takes={RESOURCE_KIND}"));
                        }
                    }
                }
                SigMemberKind::Method if m.name == "close" && arity == 0 && !m.is_static && closeable => {
                    // Declared on the root types once; overrides inherit the row.
                    if t.name == AUTO_CLOSEABLE || t.name == "java.io.Closeable" {
                        type_rows.push(format!(
                            "resource {}.close/0 receiver release={RESOURCE_KIND} subtypes",
                            t.name
                        ));
                    }
                }
                SigMemberKind::Method | SigMemberKind::Field => {
                    let sel = if m.kind == SigMemberKind::Method && !m.varargs {
                        format!("{}.{}/{arity}", t.name, m.name)
                    } else {
                        format!("{}.{}", t.name, m.name)
                    };
                    match m.nullable {
                        Some(true) => type_rows.push(format!("nullable {sel} return")),
                        Some(false) => type_rows.push(format!("nonnull {sel} return")),
                        None if is_optional(&m.ret) => type_rows.push(format!("nonnull {sel} return")),
                        None => {}
                    }
                }
                _ => {}
            }
        }
        // Overloads of equal arity give equal rows.
        let mut seen = HashSet::new();
        type_rows.retain(|r| seen.insert(r.clone()));
        rows.extend(type_rows);
    }
    for r in rows {
        out.push_str(&r);
        out.push('\n');
    }
    out
}

/// Checks selectors against the types of a library. Owners outside the library's packages
/// are not checked.
#[derive(Debug)]
pub struct SignatureResolver<'a> {
    index: Index<'a>,
    packages: HashSet<&'a str>,
}

impl<'a> SignatureResolver<'a> {
    #[must_use]
    pub fn new(types: &'a [SigType]) -> Self {
        let index = Index::new(types);
        let mut packages = HashSet::new();
        for t in types {
            // The package is the prefix of lower-case segments.
            let segments: Vec<&str> = t.name.split('.').collect();
            let n = segments.iter().take_while(|s| s.starts_with(|c: char| c.is_ascii_lowercase())).count();
            if n > 0 {
                let len = segments[..n].iter().map(|s| s.len()).sum::<usize>() + n - 1;
                packages.insert(&t.name[..len]);
            }
        }
        Self { index, packages }
    }

    fn arity_fits(m: &SigMember, arity: Option<usize>) -> bool {
        match (m.kind, arity) {
            (_, None) => true,
            (SigMemberKind::Field | SigMemberKind::EnumConstant, Some(n)) => n == 0,
            (_, Some(n)) => m.params.len() == n || (m.varargs && n + 1 >= m.params.len()),
        }
    }
}

impl Resolver for SignatureResolver<'_> {
    fn resolve(&self, sel: &Selector) -> Resolution {
        if sel.owner == "*" {
            return Resolution::Unchecked;
        }
        let Some(&t) = self.index.by_name.get(sel.owner.as_str()) else {
            let mut owner = sel.owner.as_str();
            while let Some((head, _)) = owner.rsplit_once('.') {
                if self.packages.contains(head) {
                    return Resolution::NoType;
                }
                owner = head;
            }
            return Resolution::Unchecked;
        };
        if sel.method == "<init>" {
            let found = t
                .members
                .iter()
                .any(|m| m.kind == SigMemberKind::Constructor && Self::arity_fits(m, sel.arity));
            // A class without declared constructors has the implicit one.
            let implicit = t.kind == SigKind::Class
                && !t.members.iter().any(|m| m.kind == SigMemberKind::Constructor)
                && sel.arity.is_none_or(|n| n == 0);
            return if found || implicit { Resolution::Found } else { Resolution::NoMember };
        }
        let found = self.index.ancestry(&t.name).iter().any(|a| {
            a.members.iter().any(|m| {
                m.kind != SigMemberKind::Constructor
                    && (if sel.prefix { m.name.starts_with(&sel.method) } else { m.name == sel.method })
                    && Self::arity_fits(m, sel.arity)
            })
        });
        // Every type has the methods of Object, which a model may leave out.
        let object = !found
            && self.index.by_name.get("java.lang.Object").is_some_and(|o| {
                o.members.iter().any(|m| m.name == sel.method && Self::arity_fits(m, sel.arity))
            });
        if found || object { Resolution::Found } else { Resolution::NoMember }
    }
}
