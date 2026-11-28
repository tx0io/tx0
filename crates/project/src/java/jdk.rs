//! A compact model of the most used types of the JDK.
//!
//! The model is written as signature files in `data/jdk`, one per group of packages, in a
//! format of this crate:
//!
//! ```text
//! package java.util
//! import java.util.function.Predicate
//!
//! class ArrayList<E> extends AbstractList<E> implements List<E>, RandomAccess
//!   new(int)
//!   boolean removeIf(Predicate<? super E>)
//!   static <T> List<T> of(T...)
//!   static final int SIZE
//! enum TimeUnit
//!   SECONDS
//! ```
//!
//! A line without indentation declares a type: modifiers (`abstract`, `final`), the kind
//! (`class`, `interface`, `enum`), the name with type parameters and the supertypes. An
//! indented line declares a member of the type above: modifiers (`static`, `final`,
//! `abstract`, `deprecated`), then a constructor `new(...)`, a method with optional type
//! parameters, a field `Type name`, or an enum constant. Names resolve in the file's
//! package, then through its imports, then in `java.lang`; qualified names stand for
//! themselves. `#` starts a comment.
//!
//! The model holds the supertypes of each type completely, and of its members those the
//! rules type, each name with all its overloads, so that overload resolution never picks
//! an overload because a better one is missing. A member the model leaves out has an
//! unknown type; nothing is reported because a member is absent.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::written::Written;
use crate::summary::{MemberKind, TypeKind, flag};

const FILES: [&str; 6] = [
    include_str!("../../data/jdk/java.lang.sig"),
    include_str!("../../data/jdk/java.io.sig"),
    include_str!("../../data/jdk/java.util.sig"),
    include_str!("../../data/jdk/java.util.function.sig"),
    include_str!("../../data/jdk/java.util.concurrent.sig"),
    include_str!("../../data/jdk/java.misc.sig"),
];

/// A type of the model.
#[derive(Clone, Debug)]
pub struct JdkType {
    /// The qualified name, as `java.util.Map.Entry`.
    pub name: Box<str>,
    pub kind: TypeKind,
    /// [`flag::ABSTRACT`] and [`flag::FINAL`].
    pub flags: u32,
    pub tparams: Vec<Box<str>>,
    /// The superclass first, if it has one, then the interfaces; names are qualified.
    pub supers: Vec<Written>,
    pub members: Vec<JdkMember>,
}

/// A member of a type of the model. Names in its types are qualified.
#[derive(Clone, Debug)]
pub struct JdkMember {
    pub name: Box<str>,
    pub kind: MemberKind,
    /// [`flag::STATIC`], [`flag::FINAL`], [`flag::ABSTRACT`], [`flag::VARARGS`] and
    /// [`flag::DEPRECATED`].
    pub flags: u32,
    pub tparams: Vec<Box<str>>,
    pub params: Vec<Written>,
    /// The type of a field or the return type of a method; `void` for constructors.
    pub ty: Written,
}

/// See the [module documentation](self).
#[derive(Debug)]
pub struct Jdk {
    types: Vec<JdkType>,
    by_name: HashMap<Box<str>, u32>,
}

impl Jdk {
    /// The model, parsed once.
    ///
    /// # Panics
    ///
    /// If a signature file is malformed, which the tests of this crate rule out.
    #[must_use]
    pub fn get() -> &'static Self {
        static JDK: OnceLock<Jdk> = OnceLock::new();
        JDK.get_or_init(|| Self::parse(&FILES).expect("the JDK signature files parse"))
    }

    #[must_use]
    pub fn find(&self, qualified: &str) -> Option<u32> {
        self.by_name.get(qualified).copied()
    }

    #[must_use]
    pub fn ty(&self, i: u32) -> &JdkType {
        &self.types[i as usize]
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.types.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    /// Whether `package` is a package of the model.
    #[must_use]
    pub fn has_package(&self, package: &str) -> bool {
        self.types.iter().any(|t| t.name.rsplit_once('.').is_some_and(|(p, _)| p == package))
    }

    /// Parses signature files, see the [module documentation](self).
    ///
    /// # Errors
    ///
    /// A message with the line that cannot be read.
    pub fn parse(files: &[&str]) -> Result<Self, String> {
        let mut raw = Vec::new();
        for file in files {
            parse_file(file, &mut raw)?;
        }
        let mut by_name = HashMap::new();
        for (i, r) in (0u32..).zip(&raw) {
            if by_name.insert(r.name.clone(), i).is_some() {
                return Err(format!("{} is declared twice", r.name));
            }
        }
        let names: std::collections::HashSet<Box<str>> = by_name.keys().cloned().collect();
        let mut types = Vec::with_capacity(raw.len());
        for r in raw {
            let class_vars: Vec<Box<str>> = r.tparams.clone();
            let scope = Scope { package: &r.package, imports: &r.imports, names: &names, outer: &r.name };
            let resolve = |text: &str, vars: &[Box<str>]| -> Result<Written, String> {
                let is_var = |n: &str| vars.iter().any(|v| &**v == n) || class_vars.iter().any(|v| &**v == n);
                let w = Written::parse(text, &is_var)
                    .ok_or_else(|| format!("{}: cannot read type `{text}`", r.name))?;
                Ok(scope.qualify(w))
            };
            let mut supers = Vec::new();
            for s in &r.supers {
                supers.push(resolve(s, &[])?);
            }
            let mut members = Vec::new();
            for m in &r.members {
                let mut params = Vec::new();
                for p in &m.params {
                    params.push(resolve(p, &m.tparams)?);
                }
                let ty = match &m.ty {
                    Some(t) => resolve(t, &m.tparams)?,
                    None if m.kind == MemberKind::EnumConstant => Written::Named(r.name.clone(), Vec::new()),
                    None => Written::Prim(super::written::Prim::Void),
                };
                members.push(JdkMember {
                    name: m.name.clone(),
                    kind: m.kind,
                    flags: m.flags,
                    tparams: m.tparams.clone(),
                    params,
                    ty,
                });
            }
            types.push(JdkType {
                name: r.name,
                kind: r.kind,
                flags: r.flags,
                tparams: r.tparams,
                supers,
                members,
            });
        }
        Ok(Self { types, by_name })
    }
}

struct Scope<'a> {
    package: &'a str,
    imports: &'a HashMap<Box<str>, Box<str>>,
    names: &'a std::collections::HashSet<Box<str>>,
    /// The type being declared, whose member types are in scope.
    outer: &'a str,
}

impl Scope<'_> {
    fn qualify(&self, w: Written) -> Written {
        match w {
            Written::Named(name, args) => {
                let args = args.into_iter().map(|a| self.qualify(a)).collect();
                Written::Named(self.name(&name).into(), args)
            }
            Written::Array(e) => Written::Array(Box::new(self.qualify(*e))),
            Written::Wildcard(Some(b)) => Written::Wildcard(Some(Box::new(self.qualify(*b)))),
            other => other,
        }
    }

    fn name(&self, name: &str) -> String {
        let (first, rest) = name.split_once('.').map_or((name, None), |(f, r)| (f, Some(r)));
        let join = |base: &str| match rest {
            Some(r) => format!("{base}.{r}"),
            None => base.to_owned(),
        };
        let nested = format!("{}.{name}", self.outer);
        if self.names.contains(nested.as_str()) {
            return nested;
        }
        if let Some(full) = self.imports.get(first) {
            return join(full);
        }
        let local = format!("{}.{first}", self.package);
        if self.names.contains(local.as_str()) {
            return join(&local);
        }
        let lang = format!("java.lang.{first}");
        if self.names.contains(lang.as_str()) {
            return join(&lang);
        }
        if first.starts_with(|c: char| c.is_ascii_lowercase()) {
            return name.to_owned();
        }
        join(&local)
    }
}

struct RawType {
    package: Box<str>,
    imports: HashMap<Box<str>, Box<str>>,
    name: Box<str>,
    kind: TypeKind,
    flags: u32,
    tparams: Vec<Box<str>>,
    supers: Vec<String>,
    members: Vec<RawMember>,
}

struct RawMember {
    name: Box<str>,
    kind: MemberKind,
    flags: u32,
    tparams: Vec<Box<str>>,
    params: Vec<String>,
    ty: Option<String>,
}

fn parse_file(text: &str, out: &mut Vec<RawType>) -> Result<(), String> {
    let mut package: Box<str> = "".into();
    let mut imports: HashMap<Box<str>, Box<str>> = HashMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("");
        if line.trim().is_empty() {
            continue;
        }
        let err = |what: &str| format!("line {}: {what}: `{}`", n + 1, line.trim());
        let indented = line.starts_with(' ');
        let line = line.trim();
        if indented {
            let ty = out.last_mut().ok_or_else(|| err("member outside a type"))?;
            ty.members.push(parse_member(line).ok_or_else(|| err("cannot read member"))?);
            continue;
        }
        if let Some(p) = line.strip_prefix("package ") {
            package = p.trim().into();
            imports.clear();
            continue;
        }
        if let Some(q) = line.strip_prefix("import ") {
            let q = q.trim();
            let simple = q.rsplit('.').next().unwrap_or(q);
            imports.insert(simple.into(), q.into());
            continue;
        }
        let ty = parse_type_line(line, &package, &imports).ok_or_else(|| err("cannot read type"))?;
        out.push(ty);
    }
    Ok(())
}

/// Splits at commas outside angle brackets.
fn split_top(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                out.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let last = text[start..].trim();
    if !last.is_empty() {
        out.push(last);
    }
    out
}

/// The text up to the end of a leading `<...>`, and the rest.
fn angle_prefix(text: &str) -> Option<(&str, &str)> {
    if !text.starts_with('<') {
        return Some(("", text));
    }
    let mut depth = 0;
    for (i, c) in text.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&text[1..i], text[i + 1..].trim_start()));
                }
            }
            _ => {}
        }
    }
    None
}

/// The names of type parameters such as `K, V extends Comparable<V>`.
fn tparam_names(text: &str) -> Vec<Box<str>> {
    split_top(text).iter().filter_map(|p| p.split_whitespace().next()).map(Into::into).collect()
}

fn parse_type_line(line: &str, package: &str, imports: &HashMap<Box<str>, Box<str>>) -> Option<RawType> {
    let mut flags = 0;
    let mut rest = line;
    let kind = loop {
        let (word, after) = rest.split_once(' ')?;
        rest = after.trim_start();
        match word {
            "abstract" => flags |= flag::ABSTRACT,
            "final" => flags |= flag::FINAL,
            "class" => break TypeKind::Class,
            "interface" => break TypeKind::Interface,
            "enum" => break TypeKind::Enum,
            "record" => break TypeKind::Record,
            _ => return None,
        }
    };
    let name_end = rest.find(['<', ' ']).unwrap_or(rest.len());
    let name = &rest[..name_end];
    rest = &rest[name_end..];
    let (tparams, after) = angle_prefix(rest)?;
    let tparams = tparam_names(tparams);
    let mut supers = Vec::new();
    let mut extends = String::new();
    let mut implements = String::new();
    let after = after.trim();
    let (ext, imp) = if let Some(e) = after.strip_prefix("extends ") {
        match e.split_once(" implements ") {
            Some((a, b)) => (a, b),
            None => (e, ""),
        }
    } else if let Some(i) = after.strip_prefix("implements ") {
        ("", i)
    } else if after.is_empty() {
        ("", "")
    } else {
        return None;
    };
    extends.push_str(ext);
    implements.push_str(imp);
    supers.extend(split_top(&extends).into_iter().map(str::to_owned));
    supers.extend(split_top(&implements).into_iter().map(str::to_owned));
    if kind == TypeKind::Interface {
        flags |= flag::ABSTRACT;
    }
    Some(RawType {
        package: package.into(),
        imports: imports.clone(),
        name: format!("{package}.{name}").into(),
        kind,
        flags,
        tparams,
        supers,
        members: Vec::new(),
    })
}

fn parse_member(line: &str) -> Option<RawMember> {
    let mut flags = 0;
    let mut rest = line;
    loop {
        let word = rest.split([' ', '(']).next()?;
        let f = match word {
            "static" => flag::STATIC,
            "final" => flag::FINAL,
            "abstract" => flag::ABSTRACT,
            "default" => flag::DEFAULT,
            "deprecated" => flag::DEPRECATED,
            _ => break,
        };
        flags |= f;
        rest = rest[word.len()..].trim_start();
    }
    let (tparams, rest) = angle_prefix(rest)?;
    let tparams = tparam_names(tparams);
    if let Some(open) = rest.find('(') {
        let close = rest.rfind(')')?;
        let head = rest[..open].trim();
        let params: Vec<String> = split_top(&rest[open + 1..close]).into_iter().map(str::to_owned).collect();
        if params.last().is_some_and(|p| p.ends_with("...")) {
            flags |= flag::VARARGS;
        }
        if head == "new" {
            return Some(RawMember {
                name: "<init>".into(),
                kind: MemberKind::Constructor,
                flags,
                tparams,
                params,
                ty: None,
            });
        }
        let (ty, name) = head.rsplit_once(' ')?;
        return Some(RawMember {
            name: name.into(),
            kind: MemberKind::Method,
            flags,
            tparams,
            params,
            ty: Some(ty.trim().to_owned()),
        });
    }
    match rest.rsplit_once(' ') {
        Some((ty, name)) => Some(RawMember {
            name: name.into(),
            kind: MemberKind::Field,
            flags,
            tparams,
            params: Vec::new(),
            ty: Some(ty.trim().to_owned()),
        }),
        None => Some(RawMember {
            name: rest.into(),
            kind: MemberKind::EnumConstant,
            flags: flags | flag::STATIC | flag::FINAL,
            tparams,
            params: Vec::new(),
            ty: None,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::Jdk;

    #[test]
    fn signature_files_parse() {
        let jdk = Jdk::parse(&super::FILES).expect("the signature files parse");
        assert!(jdk.find("java.util.ArrayList").is_some());
        assert!(jdk.find("java.util.Map.Entry").is_some());
    }

    /// Subtype questions are answered only when every supertype is known, so each supertype
    /// the model names is a type of the model.
    #[test]
    fn every_supertype_is_in_the_model() {
        let jdk = Jdk::get();
        let mut missing = Vec::new();
        for i in 0..u32::try_from(jdk.len()).unwrap_or(0) {
            let t = jdk.ty(i);
            for s in &t.supers {
                if let Some(name) = s.name()
                    && jdk.find(name).is_none()
                {
                    missing.push(format!("{} > {name}", t.name));
                }
            }
        }
        assert!(missing.is_empty(), "supertypes outside the model: {missing:?}");
    }
}
