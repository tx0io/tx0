//! Line coverage from the reports of test tools: lcov tracefiles, Cobertura XML and `JaCoCo`
//! XML, read by small parsers of our own, and the mapping of their paths to the files of a
//! tree.
//!
//! A line is coverable when a report lists it, and covered when it was run at least once.
//! Branch coverage is not read.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;

mod xml;

use xml::{Event, Reader, attribute};

/// The formats that are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Lcov,
    Cobertura,
    Jacoco,
}

impl Format {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lcov => "lcov",
            Self::Cobertura => "cobertura",
            Self::Jacoco => "jacoco",
        }
    }
}

/// Why a report cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// The lines of a file that a report lists, with how often each ran.
pub type Lines = BTreeMap<u32, u64>;

/// What one or more reports say, by the paths they use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Coverage {
    pub files: BTreeMap<String, Lines>,
    /// Directories the paths of a Cobertura report are relative to.
    pub sources: Vec<String>,
}

impl Coverage {
    /// Adds another report. A line listed by both counts the runs of both.
    pub fn merge(&mut self, other: Self) {
        for (path, lines) in other.files {
            let mine = self.files.entry(path).or_default();
            for (line, hits) in lines {
                let slot = mine.entry(line).or_insert(0);
                *slot = slot.saturating_add(hits);
            }
        }
        let mut known: HashSet<String> = self.sources.iter().cloned().collect();
        for source in other.sources {
            if known.insert(source.clone()) {
                self.sources.push(source);
            }
        }
    }

    /// The report's files as files of a tree: `tree` holds the paths of the tree, relative
    /// to `root` (an absolute path written with `/`). A path of the report is taken as it
    /// is, relative to a source directory, relative to the root when it is absolute below
    /// it, or by its longest ending that names one file of the tree.
    #[must_use]
    pub fn map(&self, tree: &[&str], root: &str) -> Mapped {
        let set: BTreeSet<&str> = tree.iter().copied().collect();
        // Built on the first path that needs it.
        let mut endings = None;
        let root = root.trim_end_matches('/');
        let mut mapped = Mapped::default();
        for (raw, lines) in &self.files {
            let path = normalize(raw);
            let mut candidates = vec![path.clone()];
            for source in &self.sources {
                candidates.push(format!("{}/{}", normalize(source).trim_end_matches('/'), path));
            }
            let found = candidates.iter().find_map(|c| {
                let relative = c.strip_prefix(root).and_then(|r| r.strip_prefix('/')).unwrap_or(c);
                set.get(relative).copied()
            });
            let found = found.or_else(|| by_ending(&path, endings.get_or_insert_with(|| Endings::new(tree))));
            match found {
                Some(file) => {
                    let mine = mapped.files.entry(file.to_owned()).or_default();
                    for (line, hits) in lines {
                        let slot = mine.entry(*line).or_insert(0);
                        *slot = slot.saturating_add(*hits);
                    }
                }
                None => mapped.unmapped.push(raw.clone()),
            }
        }
        mapped
    }
}

/// How the lines of a file read again are combined with those read before.
#[derive(Clone, Copy)]
enum Combine {
    /// The runs of both count.
    Sum,
    /// The larger count holds.
    Max,
    /// The later count holds.
    Replace,
}

impl Coverage {
    /// Adds the lines of a file read in one piece, as a record or a class, to those read
    /// before for the same path. Collecting them apart first saves a lookup of the path for
    /// every line.
    fn add(&mut self, file: Option<(String, Lines)>, combine: Combine) {
        let Some((path, lines)) = file else { return };
        let mine = self.files.entry(path).or_default();
        if mine.is_empty() {
            *mine = lines;
            return;
        }
        for (line, hits) in lines {
            let slot = mine.entry(line).or_insert(0);
            *slot = match combine {
                Combine::Sum => slot.saturating_add(hits),
                Combine::Max => (*slot).max(hits),
                Combine::Replace => hits,
            };
        }
    }
}

fn normalize(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut path = path.as_str();
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    path.to_owned()
}

/// Every ending of the tree's paths at a `/` (each path itself included), with the first
/// path that ends so and how many do.
struct Endings<'t>(HashMap<&'t str, (&'t str, usize)>);

impl<'t> Endings<'t> {
    fn new(tree: &[&'t str]) -> Self {
        let mut endings: HashMap<&str, (&str, usize)> = HashMap::new();
        for &path in tree {
            let starts = std::iter::once(0).chain(path.match_indices('/').map(|(at, _)| at + 1));
            for start in starts {
                endings.entry(&path[start..]).or_insert((path, 0)).1 += 1;
            }
        }
        Self(endings)
    }
}

/// The one file of the tree whose path ends with the longest ending of `path`.
fn by_ending<'t>(path: &str, endings: &Endings<'t>) -> Option<&'t str> {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    let joined = parts.join("/");
    // Each `parts[start..].join("/")` is an ending of `joined`.
    let mut at = 0;
    for part in &parts {
        match endings.0.get(&joined[at..]) {
            Some(&(one, 1)) => return Some(one),
            None => {}
            // Several files end the same way; a longer ending did not decide, a shorter
            // one will not either.
            Some(_) => return None,
        }
        at += part.len() + 1;
    }
    None
}

/// Coverage by the paths of a tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mapped {
    pub files: BTreeMap<String, Lines>,
    /// Paths of the reports that name no file of the tree.
    pub unmapped: Vec<String>,
}

/// Coverable and covered lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub coverable: u64,
    pub covered: u64,
}

impl Count {
    pub fn add(&mut self, other: Self) {
        self.coverable += other.coverable;
        self.covered += other.covered;
    }

    /// Counts the lines of `lines` for which `keep` holds.
    #[must_use]
    pub fn of(lines: &Lines, keep: impl Fn(u32) -> bool) -> Self {
        let mut count = Self::default();
        for (&line, &hits) in lines {
            if keep(line) {
                count.coverable += 1;
                count.covered += u64::from(hits > 0);
            }
        }
        count
    }
}

impl Mapped {
    /// The coverable and covered lines of every file together.
    #[must_use]
    pub fn total(&self) -> Count {
        let mut total = Count::default();
        for lines in self.files.values() {
            total.add(Count::of(lines, |_| true));
        }
        total
    }
}

/// Reads a report in any of the formats, recognized by its content.
///
/// # Errors
///
/// If the text is in none of the formats, or malformed.
pub fn parse(text: &str) -> Result<(Format, Coverage), Error> {
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with('<') {
        let mut reader = Reader::new(text);
        let root = loop {
            match reader.next_event().map_err(Error)? {
                Some(Event::Start { name, .. }) => break name,
                Some(_) => {}
                None => return Err(Error("an XML document without elements".into())),
            }
        };
        return match root {
            "coverage" => cobertura(text).map(|c| (Format::Cobertura, c)),
            "report" => jacoco(text).map(|c| (Format::Jacoco, c)),
            other => Err(Error(format!(
                "an XML report with the root element `{other}`; expected Cobertura's `coverage` or JaCoCo's `report`"
            ))),
        };
    }
    lcov(text).map(|c| (Format::Lcov, c))
}

/// Reads an lcov tracefile: `SF:` starts a file, `DA:line,hits` gives a line and
/// `end_of_record` ends the file.
///
/// # Errors
///
/// On `DA` lines outside a file or with values that are not numbers, and on text without
/// any file.
pub fn lcov(text: &str) -> Result<Coverage, Error> {
    let mut coverage = Coverage::default();
    // The file of the record being read, with its lines so far.
    let mut current: Option<(String, Lines)> = None;
    let mut seen = false;
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if let Some(path) = line.strip_prefix("SF:") {
            coverage.add(current.take(), Combine::Sum);
            current = Some((path.to_owned(), Lines::new()));
            seen = true;
        } else if let Some(data) = line.strip_prefix("DA:") {
            let bad = || Error(format!("line {}: `{line}` is not `DA:line,hits`", number + 1));
            let (_, lines) =
                current.as_mut().ok_or_else(|| Error(format!("line {}: `DA` before `SF`", number + 1)))?;
            let mut fields = data.split(',');
            let at: u32 = fields.next().and_then(|f| f.trim().parse().ok()).ok_or_else(bad)?;
            // Some tools write negative or fractional counts; any run counts as one.
            let hits = fields.next().map(str::trim).ok_or_else(bad)?;
            let hits = hits
                .parse::<u64>()
                .ok()
                .or_else(|| hits.parse::<f64>().ok().map(|f| u64::from(f > 0.0)))
                .ok_or_else(bad)?;
            let slot = lines.entry(at).or_insert(0);
            *slot = slot.saturating_add(hits);
        } else if line == "end_of_record" {
            coverage.add(current.take(), Combine::Sum);
        }
    }
    coverage.add(current, Combine::Sum);
    if seen { Ok(coverage) } else { Err(Error("no `SF:` line; not an lcov tracefile".into())) }
}

/// Reads a Cobertura report: the `line` elements of each `class` with its `filename`, and
/// the `source` directories. Lines listed again under `methods` are not counted twice.
///
/// # Errors
///
/// If the XML is malformed or a line has no number.
pub fn cobertura(text: &str) -> Result<Coverage, Error> {
    let mut coverage = Coverage::default();
    let mut reader = Reader::new(text);
    let mut stack: Vec<&str> = Vec::new();
    let mut file: Option<(String, Lines)> = None;
    // The sources so far, for a report that lists many.
    let mut sources: HashSet<String> = HashSet::new();
    while let Some(event) = reader.next_event().map_err(Error)? {
        match event {
            Event::Start { name, attributes, empty } => {
                if name == "class" {
                    coverage.add(file.take(), Combine::Max);
                    file = attribute(&attributes, "filename").map(|f| (f.to_owned(), Lines::new()));
                } else if name == "line"
                    && stack.last() == Some(&"lines")
                    && stack.iter().rev().nth(1) == Some(&"class")
                {
                    let (_, lines) =
                        file.as_mut().ok_or_else(|| Error("a `line` outside a `class`".into()))?;
                    let number = number(&attributes, "number")?;
                    let hits =
                        attribute(&attributes, "hits").and_then(|h| h.parse::<u64>().ok()).unwrap_or(0);
                    // Classes of one file, such as nested ones, list the same lines.
                    let slot = lines.entry(number).or_insert(0);
                    *slot = (*slot).max(hits);
                }
                if !empty {
                    stack.push(name);
                }
            }
            Event::End { name } => {
                stack.pop();
                if name == "class" {
                    coverage.add(file.take(), Combine::Max);
                }
            }
            Event::Text(text) => {
                if stack.last() == Some(&"source") {
                    let source = text.trim().to_owned();
                    if !source.is_empty() && sources.insert(source.clone()) {
                        coverage.sources.push(source);
                    }
                }
            }
        }
    }
    coverage.add(file, Combine::Max);
    Ok(coverage)
}

/// Reads a `JaCoCo` report: the `line` elements of each `sourcefile`, under the directory of
/// its `package`. A line is covered when one of its instructions was run (`ci`).
///
/// # Errors
///
/// If the XML is malformed or a line has no number.
pub fn jacoco(text: &str) -> Result<Coverage, Error> {
    let mut coverage = Coverage::default();
    let mut reader = Reader::new(text);
    let mut package = String::new();
    let mut file: Option<(String, Lines)> = None;
    while let Some(event) = reader.next_event().map_err(Error)? {
        match event {
            Event::Start { name: "package", attributes, .. } => {
                attribute(&attributes, "name").unwrap_or("").clone_into(&mut package);
            }
            Event::Start { name: "sourcefile", attributes, .. } => {
                let name = attribute(&attributes, "name").unwrap_or("");
                let path = if package.is_empty() { name.to_owned() } else { format!("{package}/{name}") };
                coverage.add(file.take(), Combine::Replace);
                file = Some((path, Lines::new()));
            }
            Event::Start { name: "line", attributes, .. } => {
                let Some((_, lines)) = &mut file else { continue };
                let number = number(&attributes, "nr")?;
                let covered = attribute(&attributes, "ci").and_then(|c| c.parse::<u64>().ok()).unwrap_or(0);
                let missed = attribute(&attributes, "mi").and_then(|c| c.parse::<u64>().ok()).unwrap_or(0);
                if covered + missed > 0 {
                    lines.insert(number, covered);
                }
            }
            Event::End { name: "sourcefile" } => coverage.add(file.take(), Combine::Replace),
            Event::End { name: "package" } => package.clear(),
            _ => {}
        }
    }
    coverage.add(file, Combine::Replace);
    Ok(coverage)
}

fn number(attributes: &[(&str, String)], name: &str) -> Result<u32, Error> {
    attribute(attributes, name)
        .and_then(|n| n.trim().parse().ok())
        .ok_or_else(|| Error(format!("a `line` without a valid `{name}`")))
}

#[cfg(test)]
mod tests {
    use super::{Endings, by_ending};

    /// The ending search as a scan of every path, to compare the map with.
    fn by_scan<'t>(path: &str, tree: &[&'t str]) -> Option<&'t str> {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        for start in 0..parts.len() {
            let ending = parts[start..].join("/");
            let matching: Vec<&str> = tree
                .iter()
                .copied()
                .filter(|p| {
                    *p == ending || (p.ends_with(&ending) && p.as_bytes()[p.len() - ending.len() - 1] == b'/')
                })
                .collect();
            match matching.as_slice() {
                [one] => return Some(one),
                [] => {}
                _ => return None,
            }
        }
        None
    }

    #[test]
    fn many_sources_are_kept_once_in_their_order() {
        use std::fmt::Write as _;
        let mut report = String::from("<coverage><sources>");
        for i in 0..20_000 {
            let _ = write!(report, "<source>src/{}</source>", i % 15_000);
        }
        report.push_str("</sources><packages/></coverage>");
        let coverage = super::cobertura(&report).unwrap();
        assert_eq!(coverage.sources.len(), 15_000);
        assert_eq!(coverage.sources[..2], ["src/0", "src/1"]);
        let mut merged = coverage.clone();
        merged.merge(coverage);
        assert_eq!(merged.sources.len(), 15_000);
    }

    #[test]
    fn endings_find_what_a_scan_finds() {
        let tree = [
            "src/a.go",
            "lib/src/a.go",
            "x/lib/src/a.go",
            "b.go",
            "pkg/b.go",
            "pkg/b.go",
            "app/main/c.ts",
            "test/main/c.ts",
            "deep/one/two/d.rs",
            "ab.go",
        ];
        let queries = [
            "a.go",
            "src/a.go",
            "/ci/x/lib/src/a.go",
            "y/lib/src/a.go",
            "ci/work/src/a.go",
            "b.go",
            "pkg/b.go",
            "./other/b.go",
            "main/c.ts",
            "/build/app/main/c.ts",
            "two/d.rs",
            "C:/w/deep/one/two/d.rs",
            "zz/d.rs",
            "b.go/",
            "",
            "e.go",
            "go",
        ];
        let endings = Endings::new(&tree);
        for query in queries {
            assert_eq!(by_ending(query, &endings), by_scan(query, &tree), "{query}");
        }
    }
}
