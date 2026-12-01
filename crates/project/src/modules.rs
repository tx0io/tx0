//! Modules of JavaScript and TypeScript: which files an import means, what a module exports,
//! who imports it, and cycles of imports.
//!
//! Only relative specifiers (`./a`, `../b/c.js`) are resolved, the way TypeScript and Node
//! do for files of the project: an explicit extension is tried as written and with the
//! TypeScript extension that compiles to it, a specifier without one tries the extensions
//! of both languages and then `index` files in a directory of that name. When a source and
//! its compiled output both exist, both are kept, and a rule must be right for each.
//! Package names, path aliases and URLs are not resolved; a module that some such
//! specifier could name is marked as possibly aliased.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::OnceLock;

use tx0_fingerprint::Fingerprint;

use crate::summary::{ExportKind, NONE, flag};
use crate::view::Project;

/// What a module exports. `open` means the list may be incomplete: the module assigns
/// to `module.exports`, has syntax errors, passes on the exports of a module outside the
/// project, or another file adds to it with `declare module`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportSet {
    pub names: Vec<Box<str>>,
    pub open: bool,
}

impl ExportSet {
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.names.binary_search_by(|n| (**n).cmp(name)).is_ok()
    }
}

#[derive(Debug, Default)]
pub(crate) struct Modules {
    /// For each file, the range of its imports' targets in `targets`, one range per import.
    import_targets: Vec<Vec<(u32, u32)>>,
    targets: Vec<u32>,
    exports: Vec<ExportSet>,
    /// For each file, the imports that may mean it: file and index of the import.
    importers: Vec<Vec<(u32, u32)>>,
    /// The cycle each file is in, as an index into `cycles`, or `NONE`.
    cycle_of: Vec<u32>,
    cycles: Vec<Vec<u32>>,
    /// The dependency print of each cycle, the same for all its members, made when first
    /// asked for.
    cycle_prints: Vec<OnceLock<Fingerprint>>,
    aliased: Vec<bool>,
    /// The files of each path without its extension, best extension first.
    stems: HashMap<Box<str>, Vec<u32>>,
}

const SOURCE_EXTENSIONS: [&str; 9] = [".ts", ".tsx", ".d.ts", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

/// Whether a specifier names a file of the project by a path relative to the importing file.
#[must_use]
pub fn is_relative(spec: &str) -> bool {
    spec == "." || spec == ".." || spec.starts_with("./") || spec.starts_with("../")
}

/// The path that `spec` names relative to the file `from`, with `.` and `..` removed, or
/// `None` if it leaves the tree.
fn join(from: &str, spec: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// The path of a module without the extension, `index` included.
fn stem(path: &str) -> &str {
    for ext in [".d.ts", ".d.mts", ".d.cts"] {
        if let Some(s) = path.strip_suffix(ext) {
            return s;
        }
    }
    match path.rsplit_once('.') {
        Some((s, ext)) if !ext.contains('/') => s,
        _ => path,
    }
}

impl Modules {
    pub(crate) fn new(project: &Project) -> Self {
        let n = project.files().len();
        let mut modules = Self {
            import_targets: Vec::with_capacity(n),
            targets: Vec::new(),
            exports: Vec::new(),
            importers: vec![Vec::new(); n],
            cycle_of: vec![NONE; n],
            cycles: Vec::new(),
            cycle_prints: Vec::new(),
            aliased: vec![false; n],
            stems: HashMap::new(),
        };
        for file in 0..u32::try_from(n).unwrap_or(0) {
            modules.stems.entry(stem(project.path(file)).into()).or_default().push(file);
        }
        for files in modules.stems.values_mut() {
            files.sort_by_key(|&f| (extension_rank(project.path(f)), f));
        }
        let mut tails: HashSet<String> = HashSet::new();
        // Files of one directory import the same modules: resolve each specifier once there.
        let mut resolved: HashMap<(&str, &str), Vec<u32>> = HashMap::new();
        for file in 0..u32::try_from(n).unwrap_or(0) {
            let summary = project.summary(file);
            let mut ranges = Vec::with_capacity(summary.imports.len());
            for (i, import) in (0u32..).zip(&summary.imports) {
                let spec = summary.str(import.module);
                let start = u32::try_from(modules.targets.len()).unwrap_or(u32::MAX);
                if is_relative(spec) {
                    let path: &str = project.path(file);
                    let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
                    let targets = resolved
                        .entry((dir, spec))
                        .or_insert_with(|| resolve(project, &modules.stems, file, spec));
                    for &t in targets.iter() {
                        modules.targets.push(t);
                        modules.importers[t as usize].push((file, i));
                    }
                } else {
                    // Compared with the paths of files without their extension, so that
                    // `@/env.mjs` may name `env.mjs` as `@/env` would.
                    let spec = SOURCE_EXTENSIONS.iter().find_map(|e| spec.strip_suffix(e)).unwrap_or(spec);
                    let parts: Vec<&str> = spec.split('/').filter(|p| !p.is_empty()).collect();
                    if let Some(last) = parts.last() {
                        tails.insert((*last).to_owned());
                    }
                    if parts.len() >= 2 {
                        tails.insert(parts[parts.len() - 2..].join("/"));
                    }
                }
                ranges.push((start, u32::try_from(modules.targets.len()).unwrap_or(u32::MAX)));
            }
            modules.import_targets.push(ranges);
        }
        for (file, aliased) in modules.aliased.iter_mut().enumerate() {
            let path = &**project.path(u32::try_from(file).unwrap_or(u32::MAX));
            let mut stem = stem(path);
            if let Some(dir) = stem.strip_suffix("/index") {
                stem = dir;
            }
            let parts: Vec<&str> = stem.split('/').collect();
            let last = parts.last().copied().unwrap_or("");
            let two = if parts.len() >= 2 { parts[parts.len() - 2..].join("/") } else { String::new() };
            *aliased = tails.contains(last) || tails.contains(&two);
        }
        let mut exports = vec![None; n];
        let mut busy = vec![false; n];
        for file in 0..u32::try_from(n).unwrap_or(0) {
            export_set(project, &modules, file, &mut exports, &mut busy, 0);
        }
        modules.exports = exports.into_iter().map(Option::unwrap_or_default).collect();
        modules.find_cycles(project);
        modules.cycle_prints = modules.cycles.iter().map(|_| OnceLock::new()).collect();
        modules
    }

    pub(crate) fn targets(&self, file: u32, import: u32) -> &[u32] {
        let Some(&(s, e)) = self.import_targets.get(file as usize).and_then(|r| r.get(import as usize))
        else {
            return &[];
        };
        self.targets.get(s as usize..e as usize).unwrap_or(&[])
    }

    pub(crate) fn exports(&self, file: u32) -> &ExportSet {
        &self.exports[file as usize]
    }

    pub(crate) fn importers(&self, file: u32) -> &[(u32, u32)] {
        &self.importers[file as usize]
    }

    pub(crate) fn aliased(&self, file: u32) -> bool {
        self.aliased[file as usize]
    }

    pub(crate) fn cycle(&self, file: u32) -> Option<&[u32]> {
        let c = *self.cycle_of.get(file as usize)?;
        self.cycles.get(c as usize).map(Vec::as_slice)
    }

    /// The print of the cycle `file` is in, made by `make` from its members the first time.
    pub(crate) fn cycle_print(
        &self,
        file: u32,
        make: impl FnOnce(&[u32]) -> Fingerprint,
    ) -> Option<Fingerprint> {
        let c = *self.cycle_of.get(file as usize)? as usize;
        let members = self.cycles.get(c)?;
        Some(*self.cycle_prints[c].get_or_init(|| make(members)))
    }

    /// Whether an import is an edge of the graph that cycles are found in: evaluated when
    /// the module is, so not a type, a dynamic import, `require` or an augmentation.
    pub(crate) fn is_edge(import_flags: u32) -> bool {
        import_flags & (flag::TYPE_ONLY | flag::DYNAMIC | flag::REQUIRE | flag::AUGMENT) == 0
    }

    /// The modules a file imports directly, as edges of the cycle graph.
    pub(crate) fn edges<'a>(
        &'a self,
        project: &'a Project,
        file: u32,
    ) -> impl Iterator<Item = (u32, u32)> + 'a {
        let summary = project.summary(file);
        (0u32..)
            .zip(&summary.imports)
            .filter(|(_, i)| Self::is_edge(i.flags))
            .filter_map(move |(i, _)| self.targets(file, i).first().map(|&t| (i, t)))
    }

    /// Strongly connected components of the import graph with more than one module, by
    /// Tarjan's algorithm without recursion.
    fn find_cycles(&mut self, project: &Project) {
        let n = project.files().len();
        let adjacency: Vec<Vec<u32>> = (0..u32::try_from(n).unwrap_or(0))
            .map(|f| {
                let mut out: Vec<u32> = self.edges(project, f).map(|(_, t)| t).collect();
                out.sort_unstable();
                out.dedup();
                out
            })
            .collect();
        let mut index = vec![NONE; n];
        let mut low = vec![0u32; n];
        let mut on_stack = vec![false; n];
        let mut stack: Vec<u32> = Vec::new();
        let mut next = 0u32;
        for root in 0..n {
            if index[root] != NONE {
                continue;
            }
            let mut work: Vec<(u32, usize)> = vec![(u32::try_from(root).unwrap_or(0), 0)];
            while let Some(&mut (v, ref mut edge)) = work.last_mut() {
                let vi = v as usize;
                if *edge == 0 && index[vi] == NONE {
                    index[vi] = next;
                    low[vi] = next;
                    next += 1;
                    stack.push(v);
                    on_stack[vi] = true;
                }
                if let Some(&w) = adjacency[vi].get(*edge) {
                    *edge += 1;
                    let wi = w as usize;
                    if index[wi] == NONE {
                        work.push((w, 0));
                    } else if on_stack[wi] {
                        low[vi] = low[vi].min(index[wi]);
                    }
                    continue;
                }
                work.pop();
                if let Some(&(parent, _)) = work.last() {
                    low[parent as usize] = low[parent as usize].min(low[vi]);
                }
                if low[vi] == index[vi] {
                    let mut component = Vec::new();
                    while let Some(w) = stack.pop() {
                        on_stack[w as usize] = false;
                        component.push(w);
                        if w == v {
                            break;
                        }
                    }
                    if component.len() > 1 {
                        component.sort_unstable();
                        let id = u32::try_from(self.cycles.len()).unwrap_or(NONE);
                        for &m in &component {
                            self.cycle_of[m as usize] = id;
                        }
                        self.cycles.push(component);
                    }
                }
            }
        }
    }

    pub(crate) fn heap_size(&self) -> usize {
        let ranges: usize = self.import_targets.iter().map(|r| r.capacity() * 8 + 24).sum();
        let exports: usize =
            self.exports.iter().map(|e| e.names.iter().map(|n| n.len() + 16).sum::<usize>() + 32).sum();
        let importers: usize = self.importers.iter().map(|r| r.capacity() * 8 + 24).sum();
        let cycles: usize = self.cycles.iter().map(|c| c.capacity() * 4 + 24 + 40).sum();
        let stems: usize = self.stems.iter().map(|(k, v)| k.len() + v.capacity() * 4 + 48).sum();
        ranges + self.targets.capacity() * 4 + exports + importers + cycles + self.cycle_of.len() * 5 + stems
    }
}

/// The files a relative specifier may mean, see the [module documentation](self).
pub(crate) fn resolve(
    project: &Project,
    stems: &HashMap<Box<str>, Vec<u32>>,
    from: u32,
    spec: &str,
) -> Vec<u32> {
    let Some(base) = join(project.path(from), spec) else { return Vec::new() };
    let mut found = Vec::new();
    let try_path = |p: &str, found: &mut Vec<u32>| {
        if let Some(f) = project.file_of(p)
            && !found.contains(&f)
        {
            found.push(f);
        }
    };
    let explicit = [
        (".js", &[".ts", ".tsx", ".d.ts"][..]),
        (".jsx", &[".tsx"][..]),
        (".mjs", &[".mts", ".d.mts"][..]),
        (".cjs", &[".cts", ".d.cts"][..]),
    ];
    for (ext, sources) in explicit {
        if let Some(s) = base.strip_suffix(ext) {
            try_path(&base, &mut found);
            for source in sources {
                try_path(&format!("{s}{source}"), &mut found);
            }
            return found;
        }
    }
    if SOURCE_EXTENSIONS.iter().any(|e| base.ends_with(e)) {
        try_path(&base, &mut found);
        return found;
    }
    if let Some(files) = stems.get(base.as_str()) {
        return files.clone();
    }
    stems.get(format!("{base}/index").as_str()).cloned().unwrap_or_default()
}

/// The order in which TypeScript tries extensions: sources before scripts.
fn extension_rank(path: &str) -> usize {
    if path.ends_with(".d.ts") {
        return 2;
    }
    SOURCE_EXTENSIONS.iter().position(|e| path.ends_with(e)).unwrap_or(SOURCE_EXTENSIONS.len())
}

/// How many modules passed on with `export *` one list follows inside one another; a chain
/// longer than this counts as open, since each level is a frame of the stack.
const MAX_EXPORT_DEPTH: u32 = 64;

/// Lists what `file` exports into `done`, first the modules it passes on. A module met again
/// while its own list is being made, through a cycle of `export *`, counts as open, as does
/// one deeper than [`MAX_EXPORT_DEPTH`].
fn export_set(
    project: &Project,
    modules: &Modules,
    file: u32,
    done: &mut Vec<Option<ExportSet>>,
    busy: &mut Vec<bool>,
    depth: u32,
) {
    if done[file as usize].is_some() || busy[file as usize] || depth > MAX_EXPORT_DEPTH {
        return;
    }
    busy[file as usize] = true;
    let summary = project.summary(file);
    let path = project.path(file);
    let script = [".js", ".jsx", ".mjs", ".cjs"].iter().any(|e| path.ends_with(e));
    // Declarations in a declaration file are exported without saying so.
    let mut open = summary.has(flag::INCOMPLETE)
        || summary.has(flag::OPEN_EXPORTS)
        || summary.has(flag::DECLARATION_FILE)
        || (script && summary.exports.is_empty())
        || modules
            .importers(file)
            .iter()
            .any(|&(f, i)| project.summary(f).imports[i as usize].flags & flag::AUGMENT != 0);
    let mut names: BTreeSet<Box<str>> = BTreeSet::new();
    for export in &summary.exports {
        match export.kind {
            ExportKind::Local | ExportKind::Reexport | ExportKind::Namespace => {
                names.insert(summary.str(export.name).into());
            }
            ExportKind::ReexportAll => {
                let spec = summary.str(export.from);
                let targets =
                    if is_relative(spec) { resolve(project, &modules.stems, file, spec) } else { Vec::new() };
                if targets.is_empty() {
                    open = true;
                }
                for t in targets {
                    export_set(project, modules, t, done, busy, depth + 1);
                    match &done[t as usize] {
                        Some(sub) => {
                            open |= sub.open;
                            names.extend(sub.names.iter().filter(|n| &***n != "default").cloned());
                        }
                        None => open = true,
                    }
                }
            }
        }
    }
    busy[file as usize] = false;
    done[file as usize] = Some(ExportSet { names: names.into_iter().collect(), open });
}

impl Project {
    fn modules(&self) -> &Modules {
        static EMPTY: std::sync::OnceLock<Modules> = std::sync::OnceLock::new();
        self.modules.as_ref().unwrap_or_else(|| EMPTY.get_or_init(Modules::default))
    }

    /// The files an import of `file` may mean; empty for a package, an alias, or a path that
    /// names no file of the project.
    #[must_use]
    pub fn import_targets(&self, file: u32, import: u32) -> &[u32] {
        self.modules().targets(file, import)
    }

    /// The files a relative specifier written in `file` may mean.
    #[must_use]
    pub fn resolve_module(&self, file: u32, spec: &str) -> Vec<u32> {
        if is_relative(spec) { resolve(self, &self.modules().stems, file, spec) } else { Vec::new() }
    }

    /// What a module exports, with the names it passes on from other modules.
    #[must_use]
    pub fn exports(&self, file: u32) -> &ExportSet {
        static EMPTY: ExportSet = ExportSet { names: Vec::new(), open: true };
        if self.modules.is_none() {
            return &EMPTY;
        }
        self.modules().exports(file)
    }

    /// The imports of other files that may mean `file`: importing file and import index.
    #[must_use]
    pub fn importers(&self, file: u32) -> &[(u32, u32)] {
        if self.modules.is_none() {
            return &[];
        }
        self.modules().importers(file)
    }

    /// Whether a specifier that is not a relative path, such as an alias, could name the
    /// file.
    #[must_use]
    pub fn possibly_aliased(&self, file: u32) -> bool {
        self.modules.as_ref().is_none_or(|m| m.aliased(file))
    }

    /// The modules that import each other in a cycle with `file`, sorted, if there is one.
    #[must_use]
    pub fn cycle(&self, file: u32) -> Option<&[u32]> {
        self.modules.as_ref().and_then(|m| m.cycle(file))
    }

    /// The imports of `file` that are evaluated with it, with the first file each may mean.
    #[must_use]
    pub fn import_edges(&self, file: u32) -> Vec<(u32, u32)> {
        self.modules.as_ref().map_or(Vec::new(), |m| m.edges(self, file).collect())
    }

    /// The shortest chain of evaluated imports from `from` to `to`, both included, within
    /// their cycle.
    #[must_use]
    pub fn import_path(&self, from: u32, to: u32) -> Option<Vec<u32>> {
        let modules = self.modules.as_ref()?;
        let cycle = modules.cycle(from)?;
        // The member each member was reached from, by its place in the cycle.
        let mut previous = vec![NONE; cycle.len()];
        let start = cycle.binary_search(&from).ok()?;
        previous[start] = from;
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            if at == to {
                let mut path = vec![to];
                let mut cur = to;
                while cur != from {
                    cur = cycle.binary_search(&cur).map_or(from, |i| previous[i]);
                    path.push(cur);
                }
                path.reverse();
                return Some(path);
            }
            for (_, next) in modules.edges(self, at) {
                tx0_budget::check();
                if let Ok(i) = cycle.binary_search(&next)
                    && previous[i] == NONE
                {
                    previous[i] = at;
                    queue.push_back(next);
                }
            }
        }
        None
    }
}
