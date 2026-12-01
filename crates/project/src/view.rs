//! The project view: the summaries of all files of one family, merged.
//!
//! [`Project::new`] interns the type declarations of all files by qualified name, resolves
//! every supertype as written to a declaration of the project or to a name outside it, and
//! inverts the edges into a table of subtypes. For module languages it also resolves every
//! import to the files it may mean, lists what each module exports, who imports it, and
//! which modules import each other in a cycle; see [`crate::modules`].
//!
//! Building the view is a pure function of the summaries, so it can be rebuilt after any
//! change, and every answer it gives has a fingerprint ([`Project::dep_print`]) that the
//! second phase records, see [`crate::rule`].
//!
//! Resolution follows the language and gives up rather than guess: a name that could mean
//! two declarations, or a declaration that exists twice under the same qualified name in
//! parts of a tree that are equally close to the file using it, resolves to
//! [`Resolved::Unknown`].

use std::collections::HashMap;
use std::sync::Arc;

use tx0_fingerprint::{Fingerprint, StableHasher};

use crate::modules::Modules;
use crate::summary::{Family, NONE, Summary, TypeDecl, flag};

/// A type declaration of the project: the file and the index of the declaration in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId {
    pub file: u32,
    pub decl: u32,
}

/// What a type name means.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Resolved {
    /// A declaration of the project.
    Type(TypeId),
    /// A type outside the project, by qualified name, such as `java.lang.Object`.
    External(Box<str>),
    /// The name could not be resolved with certainty.
    Unknown,
}

impl Resolved {
    #[must_use]
    pub fn project(&self) -> Option<TypeId> {
        match self {
            Self::Type(t) => Some(*t),
            _ => None,
        }
    }

    #[must_use]
    pub fn is_external(&self, qualified: &str) -> bool {
        matches!(self, Self::External(q) if &**q == qualified)
    }

    /// Whether this is the type `qualified`, outside the project or declared in it, as
    /// `java.lang.Object` is when the project is the JDK itself.
    #[must_use]
    pub fn is(&self, project: &Project, qualified: &str) -> bool {
        match self {
            Self::External(q) => &**q == qualified,
            Self::Type(t) => project.qualified(*t) == qualified,
            Self::Unknown => false,
        }
    }
}

/// What a qualified name finds among the declarations of the project.
enum Lookup {
    Absent,
    Found(TypeId),
    /// Several declarations, none closer to the file than the others.
    Ambiguous,
}

/// One file of the project.
#[derive(Clone, Debug)]
pub struct ProjectFile {
    pub path: Arc<str>,
    pub summary: Arc<Summary>,
}

/// See the [module documentation](self).
#[derive(Debug)]
pub struct Project {
    family: Family,
    files: Vec<ProjectFile>,
    by_path: HashMap<Arc<str>, u32>,
    /// The global index of the first type of each file.
    type_base: Vec<u32>,
    type_ids: Vec<TypeId>,
    qualified: Vec<Box<str>>,
    by_qualified: HashMap<Box<str>, Vec<u32>>,
    /// The source root of each file: its directory without the directories of its package.
    roots: Vec<Box<str>>,
    /// The resolved supertypes of each type, in the order they are written.
    supers: Vec<Vec<Resolved>>,
    /// Declarations by the type they are declared in, each run sorted by name and then
    /// index: run `type_base[file] + file` holds the top-level types of a file, the runs
    /// after it the member types of each of its declarations. See [`Self::member_named`].
    members: Vec<u32>,
    /// Where each run of `members` starts, and one past the last.
    member_start: Vec<u32>,
    subtypes: Vec<Vec<TypeId>>,
    pub(crate) modules: Option<Modules>,
    /// The flow records of all files by key: file and index in the file's summary.
    flows: HashMap<Box<str>, Vec<(u32, u32)>>,
    /// The indexes of call targets, built when first asked for.
    pub(crate) calls: std::sync::OnceLock<crate::calls::Index>,
    /// What rules share across the files of this view, by name (see [`Project::shared`]).
    shared: std::sync::Mutex<HashMap<String, Arc<dyn std::any::Any + Send + Sync>>>,
    /// Work done once for all files of the view, see [`Project::shared_work`].
    shared_work: std::sync::atomic::AtomicU64,
    /// Whether the view holds only some files of the project, as for a check of changed
    /// files: what no file of the view does may still be done by a file outside it.
    partial: bool,
}

/// Public types of `java.lang`, which every Java file sees without an import.
const JAVA_LANG: &[&str] = &[
    "Object",
    "String",
    "Cloneable",
    "Comparable",
    "Enum",
    "Record",
    "Runnable",
    "Iterable",
    "AutoCloseable",
    "Throwable",
    "Exception",
    "RuntimeException",
    "Error",
    "Number",
    "Thread",
    "CharSequence",
    "Appendable",
    "Readable",
    "Override",
    "Deprecated",
    "FunctionalInterface",
    "SuppressWarnings",
    "SafeVarargs",
    "Integer",
    "Long",
    "Short",
    "Byte",
    "Character",
    "Boolean",
    "Double",
    "Float",
    "Void",
    "Class",
    "ClassLoader",
    "Math",
    "System",
    "StringBuilder",
    "IllegalArgumentException",
    "IllegalStateException",
    "UnsupportedOperationException",
    "NullPointerException",
    "IndexOutOfBoundsException",
    "ClassCastException",
    "InterruptedException",
    "CloneNotSupportedException",
    "ReflectiveOperationException",
    "ThreadLocal",
    "InheritableThreadLocal",
    "Process",
    "ProcessBuilder",
    "Runtime",
    "StackTraceElement",
    "ArithmeticException",
    "ArrayIndexOutOfBoundsException",
    "AssertionError",
    "LinkageError",
    "OutOfMemoryError",
    "StackOverflowError",
    "SecurityException",
    "NumberFormatException",
    "ClassNotFoundException",
    "NoSuchFieldException",
    "NoSuchMethodException",
];

impl Project {
    /// What the rules of this view keep under `name` for every file they check, made by
    /// `make` the first time it is asked for. It lives as long as the view, which is made
    /// anew for each check, so it can hold results derived from the summaries of the view;
    /// a value of another type under the same name is replaced.
    ///
    /// # Panics
    ///
    /// If a thread panicked while it held the lock of the shared values.
    pub fn shared<T: std::any::Any + Send + Sync>(&self, name: &str, make: impl FnOnce() -> T) -> Arc<T> {
        let mut shared = self.shared.lock().expect("shared values");
        if let Some(found) = shared.get(name).and_then(|v| Arc::clone(v).downcast::<T>().ok()) {
            return found;
        }
        let value = Arc::new(self.once(make));
        shared.insert(name.to_owned(), Arc::clone(&value) as Arc<dyn std::any::Any + Send + Sync>);
        value
    }

    /// Runs `make`, which is done once for all files of the view by whichever file asks
    /// first, and counts its work as [`Project::shared_work`] instead of as that file's.
    pub(crate) fn once<T>(&self, make: impl FnOnce() -> T) -> T {
        let before = tx0_budget::spent_aside();
        let value = tx0_budget::aside(make);
        self.add_shared_work(tx0_budget::spent_aside() - before);
        value
    }

    /// Counts `units` of work done for all files of the view, each piece once, however many
    /// threads check them and in whatever order.
    pub fn add_shared_work(&self, units: u64) {
        self.shared_work.fetch_add(units, std::sync::atomic::Ordering::Relaxed);
    }

    /// The work done for all files of the view rather than for one, counted once each:
    /// together with the [`crate::Outcome::work`] of its files, the work of the second
    /// phase on the view, the same with any number of threads.
    #[must_use]
    pub fn shared_work(&self) -> u64 {
        self.shared_work.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Merges the summaries of one family. Files are ordered by path, so the view does not
    /// depend on the order they are given in; of two summaries for one path the later
    /// counts.
    #[must_use]
    pub fn new(family: Family, files: Vec<ProjectFile>) -> Self {
        let mut files: Vec<ProjectFile> = files.into_iter().filter(|f| f.summary.family == family).collect();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files.reverse();
        files.dedup_by(|a, b| a.path == b.path);
        files.reverse();
        let by_path = (0u32..).zip(&files).map(|(i, f)| (Arc::clone(&f.path), i)).collect();

        let mut type_base = Vec::with_capacity(files.len());
        let mut type_ids = Vec::new();
        let mut qualified = Vec::new();
        let mut by_qualified: HashMap<Box<str>, Vec<u32>> = HashMap::new();
        for (file, f) in (0u32..).zip(&files) {
            type_base.push(u32::try_from(type_ids.len()).unwrap_or(u32::MAX));
            for decl in 0..u32::try_from(f.summary.types.len()).unwrap_or(0) {
                let g = u32::try_from(type_ids.len()).unwrap_or(u32::MAX);
                let name: Box<str> = f.summary.qualified_name(decl).into();
                by_qualified.entry(name.clone()).or_default().push(g);
                type_ids.push(TypeId { file, decl });
                qualified.push(name);
            }
        }
        let count = type_ids.len();
        let roots =
            files.iter().map(|f| source_root(&f.path, f.summary.str(f.summary.module)).into()).collect();
        let (members, member_start) = members_by_name(&files, &type_base);
        let mut project = Self {
            family,
            files,
            by_path,
            type_base,
            type_ids,
            qualified,
            by_qualified,
            roots,
            supers: vec![Vec::new(); count],
            subtypes: vec![Vec::new(); count],
            members,
            member_start,
            modules: None,
            flows: HashMap::new(),
            calls: std::sync::OnceLock::new(),
            shared: std::sync::Mutex::default(),
            shared_work: std::sync::atomic::AtomicU64::new(0),
            partial: false,
        };
        for (file, f) in (0u32..).zip(&project.files) {
            for (i, flow) in (0u32..).zip(&f.summary.flows) {
                project.flows.entry(f.summary.flow_key(flow).into()).or_default().push((file, i));
            }
        }
        if family == Family::Ecma {
            project.modules = Some(Modules::new(&project));
        } else {
            // Twice: the second round sees the supertypes of the first, for names of member
            // types inherited from a supertype. A second round can only change the
            // supertypes of a type if its first looked for member types in a type that has
            // supertypes now; the others keep what the first found.
            let mut visited = Vec::new();
            let mut first = Vec::with_capacity(count);
            for g in 0..count {
                let start = visited.len();
                let supers = project.resolve_supers(g, &mut visited);
                first.push((supers, start..visited.len()));
            }
            project.supers = first.iter().map(|(supers, _)| supers.clone()).collect();
            let second: Vec<Vec<Resolved>> = (0..count)
                .zip(first)
                .map(|(g, (supers, range))| {
                    let changed = visited[range].iter().any(|&t| !project.supertypes(t).is_empty());
                    if changed { project.resolve_supers(g, &mut Vec::new()) } else { supers }
                })
                .collect();
            project.supers = second;
            let mut subtypes = vec![Vec::new(); count];
            for (g, supers) in project.supers.iter().enumerate() {
                for s in supers {
                    if let Resolved::Type(t) = s {
                        subtypes[project.global(*t) as usize].push(project.type_ids[g]);
                    }
                }
            }
            for list in &mut subtypes {
                list.sort_unstable();
                list.dedup();
            }
            project.subtypes = subtypes;
        }
        project
    }

    #[must_use]
    pub fn family(&self) -> Family {
        self.family
    }

    /// Marks the view as holding only some files of the project.
    #[must_use]
    pub fn with_partial(mut self, partial: bool) -> Self {
        self.partial = partial;
        self
    }

    /// Whether the view holds only some files of the project.
    #[must_use]
    pub fn partial(&self) -> bool {
        self.partial
    }

    #[must_use]
    pub fn files(&self) -> &[ProjectFile] {
        &self.files
    }

    #[must_use]
    pub fn file_of(&self, path: &str) -> Option<u32> {
        self.by_path.get(path).copied()
    }

    #[must_use]
    pub fn path(&self, file: u32) -> &Arc<str> {
        &self.files[file as usize].path
    }

    #[must_use]
    pub fn summary(&self, file: u32) -> &Summary {
        &self.files[file as usize].summary
    }

    /// The flow records with this key, by file and index, in the order of the files.
    #[must_use]
    pub fn flows(&self, key: &str) -> &[(u32, u32)] {
        self.flows.get(key).map_or(&[], Vec::as_slice)
    }

    /// The number of type declarations in the project.
    #[must_use]
    pub fn type_count(&self) -> usize {
        self.type_ids.len()
    }

    /// The supertypes of the type with global index `g`, resolved with the supertypes known
    /// so far. Adds the types searched for member types to `visited`.
    fn resolve_supers(&self, g: usize, visited: &mut Vec<TypeId>) -> Vec<Resolved> {
        let TypeId { file, decl } = self.type_ids[g];
        let summary = &self.files[file as usize].summary;
        let t = &summary.types[decl as usize];
        summary
            .supers_of(t)
            .iter()
            .map(|s| self.resolve_at(file, t.outer, summary.str(s.name), visited))
            .collect()
    }

    /// The declaration named `name` that `outer` declares in `file` (a top-level one with
    /// [`NONE`]), the first one if several are.
    fn member_named(&self, file: u32, outer: u32, name: &str) -> Option<u32> {
        let summary = self.summary(file);
        let run = if outer == NONE {
            0
        } else if (outer as usize) < summary.types.len() {
            outer + 1
        } else {
            return None;
        };
        let run = (self.type_base[file as usize] + file + run) as usize;
        let decls = &self.members[self.member_start[run] as usize..self.member_start[run + 1] as usize];
        let name_of = |decl: u32| summary.str(summary.types[decl as usize].name);
        let at = decls.partition_point(|&decl| name_of(decl) < name);
        decls.get(at).copied().filter(|&decl| name_of(decl) == name)
    }

    fn global(&self, t: TypeId) -> u32 {
        self.type_base[t.file as usize] + t.decl
    }

    /// The summary and declaration of a type.
    #[must_use]
    pub fn decl(&self, t: TypeId) -> (&Summary, &TypeDecl) {
        let summary = self.summary(t.file);
        (summary, &summary.types[t.decl as usize])
    }

    #[must_use]
    pub fn qualified(&self, t: TypeId) -> &str {
        &self.qualified[self.global(t) as usize]
    }

    /// The supertypes of a type, resolved, in the order they are written.
    #[must_use]
    pub fn supertypes(&self, t: TypeId) -> &[Resolved] {
        &self.supers[self.global(t) as usize]
    }

    /// The types that name `t` as a supertype, ordered by file and declaration.
    #[must_use]
    pub fn subtypes(&self, t: TypeId) -> &[TypeId] {
        &self.subtypes[self.global(t) as usize]
    }

    /// The type declarations of the project with this qualified name.
    #[must_use]
    pub fn types_named(&self, qualified: &str) -> Vec<TypeId> {
        self.by_qualified
            .get(qualified)
            .map_or(Vec::new(), |g| g.iter().map(|&g| self.type_ids[g as usize]).collect())
    }

    /// The declaration a qualified name means for code in `from`. Code outside tests does not
    /// see test sources. Of several declarations that remain, only one in the same source
    /// root as `from` is certain to be compiled with it; anything else is ambiguous.
    fn pick(&self, candidates: &[u32], from: u32) -> Option<u32> {
        let from_test = self.summary(from).has(flag::TEST_FILE);
        let visible: Vec<u32> = candidates
            .iter()
            .copied()
            .filter(|&g| from_test || !self.summary(self.type_ids[g as usize].file).has(flag::TEST_FILE))
            .collect();
        match visible.as_slice() {
            [] => None,
            [one] => Some(*one),
            many => {
                let root = &self.roots[from as usize];
                let mut same =
                    many.iter().filter(|&&g| self.roots[self.type_ids[g as usize].file as usize] == *root);
                match (same.next(), same.next()) {
                    (Some(&g), None) => Some(g),
                    _ => None,
                }
            }
        }
    }

    fn lookup(&self, qualified: &str, from: u32) -> Lookup {
        match self.by_qualified.get(qualified) {
            None => Lookup::Absent,
            Some(candidates) => match self.pick(candidates, from) {
                Some(g) => Lookup::Found(self.type_ids[g as usize]),
                None => Lookup::Ambiguous,
            },
        }
    }

    /// Like `lookup`, among the declarations in the source root of `from` only.
    fn lookup_in_root(&self, qualified: &str, from: u32) -> Lookup {
        let Some(candidates) = self.by_qualified.get(qualified) else { return Lookup::Absent };
        let root = &self.roots[from as usize];
        let same: Vec<u32> = candidates
            .iter()
            .copied()
            .filter(|&g| self.roots[self.type_ids[g as usize].file as usize] == *root)
            .collect();
        match same.as_slice() {
            [] => Lookup::Absent,
            [one] => Lookup::Found(self.type_ids[*one as usize]),
            _ => Lookup::Ambiguous,
        }
    }

    /// The member types of `t` named `name`, declared in it.
    fn nested(&self, t: TypeId, name: &str) -> Option<TypeId> {
        self.member_named(t.file, t.decl, name).map(|decl| TypeId { file: t.file, decl })
    }

    /// A member type named `name` that `t` declares or inherits from a supertype in the
    /// project. Adds the types it searches to `visited`.
    fn member_type(&self, t: TypeId, name: &str, visited: &mut Vec<TypeId>) -> Option<TypeId> {
        let start = visited.len();
        let mut queue = vec![t];
        while let Some(at) = queue.pop() {
            let seen = &visited[start..];
            if seen.contains(&at) || seen.len() > 64 {
                continue;
            }
            visited.push(at);
            if let Some(found) = self.nested(at, name) {
                // A private member type is not inherited, but it hides the member types of
                // the same name that its class inherits.
                let private = self.decl(found).1.flags & flag::PRIVATE != 0;
                if at == t || !private {
                    return Some(found);
                }
                continue;
            }
            if let Some(supers) = self.supers.get(self.global(at) as usize) {
                queue.extend(supers.iter().filter_map(Resolved::project));
            }
        }
        None
    }

    /// What the type name `written`, such as `List`, `Map.Entry` or `java.util.List`, means
    /// in `file` inside the type `ctx` (or at the top level, with [`NONE`]).
    #[must_use]
    pub fn resolve(&self, file: u32, ctx: u32, written: &str) -> Resolved {
        self.resolve_at(file, ctx, written, &mut Vec::new())
    }

    /// [`Self::resolve`], adding the types searched for member types to `visited`.
    fn resolve_at(&self, file: u32, ctx: u32, written: &str, visited: &mut Vec<TypeId>) -> Resolved {
        if self.family != Family::Java || written.is_empty() || written.starts_with('\'') {
            return Resolved::Unknown;
        }
        let summary = self.summary(file);
        let mut segments = written.split('.');
        let first = segments.next().unwrap_or("");
        let rest: Vec<&str> = segments.collect();
        let start = self.resolve_simple(file, summary, ctx, first, !rest.is_empty(), visited);
        let mut at = match start {
            Some(Resolved::Type(t)) => t,
            Some(Resolved::External(name)) => {
                let mut name = name.into_string();
                for r in &rest {
                    name.push('.');
                    name.push_str(r);
                }
                return Resolved::External(name.into());
            }
            Some(Resolved::Unknown) => return Resolved::Unknown,
            None => {
                // A qualified name: the longest prefix that names a project type, or a type
                // outside the project if the first part looks like a package.
                if rest.is_empty() {
                    return Resolved::Unknown;
                }
                match self.lookup(written, file) {
                    Lookup::Found(t) => return Resolved::Type(t),
                    Lookup::Ambiguous => return Resolved::Unknown,
                    Lookup::Absent => {}
                }
                let looks_like_package = first.starts_with(|c: char| c.is_ascii_lowercase());
                return if looks_like_package {
                    Resolved::External(written.into())
                } else {
                    Resolved::Unknown
                };
            }
        };
        for r in rest {
            match self.member_type(at, r, visited) {
                Some(t) => at = t,
                None => return Resolved::Unknown,
            }
        }
        Resolved::Type(at)
    }

    /// The first part of a type name: `None` if nothing in scope has that name, so that a
    /// qualified name can be tried.
    fn resolve_simple(
        &self,
        file: u32,
        summary: &Summary,
        ctx: u32,
        name: &str,
        qualified: bool,
        visited: &mut Vec<TypeId>,
    ) -> Option<Resolved> {
        // Types around the use, their member types and those they inherit.
        let mut at = ctx;
        let mut steps = 0;
        while at != NONE && steps <= summary.types.len() {
            steps += 1;
            let Some(decl) = summary.types.get(at as usize) else { break };
            if summary.str(decl.name) == name {
                return Some(Resolved::Type(TypeId { file, decl: at }));
            }
            if let Some(t) = self.member_type(TypeId { file, decl: at }, name, visited) {
                return Some(Resolved::Type(t));
            }
            at = decl.outer;
        }
        if let Some(decl) = self.member_named(file, NONE, name) {
            return Some(Resolved::Type(TypeId { file, decl }));
        }
        // Single-type imports.
        let mut single =
            summary.imports.iter().filter(|i| i.flags & (flag::ON_DEMAND | flag::IMPORT_STATIC) == 0);
        if let Some(import) = single.find(|i| summary.str(i.name) == name) {
            let path = summary.str(import.module);
            return Some(match self.lookup(path, file) {
                Lookup::Found(t) => Resolved::Type(t),
                Lookup::Ambiguous => Resolved::Unknown,
                Lookup::Absent => Resolved::External(path.into()),
            });
        }
        // The file's own package.
        let package = summary.str(summary.module);
        let in_package = if package.is_empty() { name.to_owned() } else { format!("{package}.{name}") };
        let found = if package.is_empty() {
            // Files of the unnamed package see each other only when compiled together.
            self.lookup_in_root(&in_package, file)
        } else {
            self.lookup(&in_package, file)
        };
        match found {
            Lookup::Found(t) => return Some(Resolved::Type(t)),
            Lookup::Ambiguous => return Some(Resolved::Unknown),
            Lookup::Absent => {}
        }
        // Imports on demand: of a package or of the member types of a type.
        let mut found = None;
        let mut candidate = String::new();
        for import in summary.imports.iter().filter(|i| i.flags & flag::ON_DEMAND != 0) {
            candidate.clear();
            candidate.push_str(summary.str(import.module));
            candidate.push('.');
            candidate.push_str(name);
            match self.lookup(&candidate, file) {
                Lookup::Found(t) if found.is_none_or(|f| f == t) => found = Some(t),
                Lookup::Found(_) | Lookup::Ambiguous => return Some(Resolved::Unknown),
                Lookup::Absent => {}
            }
        }
        if let Some(t) = found {
            return Some(Resolved::Type(t));
        }
        candidate.clear();
        candidate.push_str("java.lang.");
        candidate.push_str(name);
        if let Lookup::Found(t) = self.lookup(&candidate, file) {
            return Some(Resolved::Type(t));
        }
        if JAVA_LANG.contains(&name) {
            // A package imported on demand could hold a type of the same name, but then the
            // name would be ambiguous and the file would not compile.
            return Some(Resolved::External(candidate.into()));
        }
        if qualified && name.starts_with(|c: char| c.is_ascii_lowercase()) {
            return None;
        }
        Some(Resolved::Unknown)
    }

    /// A fingerprint of a resolution, for the dependencies of the second phase.
    pub(crate) fn hash_resolved(&self, h: &mut StableHasher, r: &Resolved) {
        match r {
            Resolved::Type(t) => {
                h.write(&1u8);
                h.write(&**self.path(t.file));
                h.write(&t.decl);
                h.write(self.qualified(*t));
            }
            Resolved::External(name) => {
                h.write(&2u8);
                h.write(&**name);
            }
            Resolved::Unknown => h.write(&3u8),
        }
    }

    /// The fingerprint of what a dependency of the second phase reads, as it is now.
    #[must_use]
    pub fn dep_print(&self, dep: &crate::rule::DepKey) -> Fingerprint {
        crate::rule::dep_print(self, dep)
    }

    /// The memory the view holds besides the summaries, in bytes, roughly.
    #[must_use]
    pub fn heap_size(&self) -> usize {
        use std::mem::size_of;
        let names: usize = self.qualified.iter().map(|q| q.len() * 2 + 48).sum();
        let supers: usize = self.supers.iter().map(|s| s.capacity() * size_of::<Resolved>() + 24).sum();
        let subs: usize = self.subtypes.iter().map(|s| s.capacity() * size_of::<TypeId>() + 24).sum();
        let modules = self.modules.as_ref().map_or(0, Modules::heap_size);
        let members = (self.members.capacity() + self.member_start.capacity()) * 4;
        names + supers + subs + members + self.type_ids.capacity() * 8 + self.files.len() * 64 + modules
    }
}

/// The runs of [`Project::members`] and where they start.
fn members_by_name(files: &[ProjectFile], type_base: &[u32]) -> (Vec<u32>, Vec<u32>) {
    let run_of = |file: usize, summary: &Summary, outer: u32| {
        let run = if outer == NONE {
            0
        } else if (outer as usize) < summary.types.len() {
            outer as usize + 1
        } else {
            return None;
        };
        Some(type_base[file] as usize + file + run)
    };
    let runs = type_base.len() + files.iter().map(|f| f.summary.types.len()).sum::<usize>();
    let mut start = vec![0u32; runs + 1];
    for (file, f) in files.iter().enumerate() {
        for d in &f.summary.types {
            if let Some(run) = run_of(file, &f.summary, d.outer) {
                start[run + 1] += 1;
            }
        }
    }
    for run in 0..runs {
        start[run + 1] += start[run];
    }
    let mut next = start.clone();
    let mut members = vec![0u32; start[runs] as usize];
    for (file, f) in files.iter().enumerate() {
        for (decl, d) in (0u32..).zip(&f.summary.types) {
            if let Some(run) = run_of(file, &f.summary, d.outer) {
                members[next[run] as usize] = decl;
                next[run] += 1;
            }
        }
        let summary = &f.summary;
        let first = type_base[file] as usize + file;
        for run in first..=first + summary.types.len() {
            members[start[run] as usize..start[run + 1] as usize]
                .sort_unstable_by_key(|&decl| (summary.str(summary.types[decl as usize].name), decl));
        }
    }
    (members, start)
}

/// The directory of a file without the trailing directories that its package names, as
/// `core/src/main/java` for `core/src/main/java/a/b/C.java` in package `a.b`. A file whose
/// directories do not end in its package has its own directory as root.
fn source_root<'p>(path: &'p str, package: &str) -> &'p str {
    let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
    if package.is_empty() {
        return dir;
    }
    let suffix = package.replace('.', "/");
    match dir.strip_suffix(suffix.as_str()) {
        Some(root) if root.is_empty() || root.ends_with('/') => root.trim_end_matches('/'),
        _ => dir,
    }
}
