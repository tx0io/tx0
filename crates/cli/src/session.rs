//! The state of files before a coding agent changed them, so that hooks and tools report
//! only what the agent introduced.
//!
//! A session is one run of an agent: the session id of a hook's input (Claude Code, Gemini
//! CLI and Codex send `session_id`, Cursor `conversation_id`, Windsurf `trajectory_id`),
//! `TX0_SESSION`, or the life of an MCP server. For each file the session meets it keeps a
//! base: the fingerprint of the file's content before the agent's first edit and the
//! findings of that content, by rule and identity. A finding is introduced by the agent when
//! its file's base has no finding with the same rule and identity, so findings that existed
//! before stay out of the report however the agent moves the code around them.
//!
//! The base is taken from the best source there is:
//!
//! - `before`: the file as it was on disk before an edit, from a hook that runs before the
//!   edit (`tx0 hook --before`), or from the start of an MCP server for files that were
//!   already changed then. This is exact.
//! - `head`: the file at the commit the session started from, when nothing saw the file
//!   before the agent's first edit of it. Uncommitted changes made before the session then
//!   count as the agent's.
//! - `absent`: the file did not exist, so everything in it is new.
//!
//! Each base is a file of its own in the session's directory, written once, by whoever
//! comes first: hooks that run side by side never undo each other's bases, and a later edit
//! never moves the base. Sessions not used for a few days are removed.
//!
//! Beside the bases a session keeps what the hook last reported in each file, so that a
//! later edit that makes a reported finding go away can say so, marks for hints given once
//! per session, and the start of each shell command a hook saw begin, so that the hook after
//! it can find the files the command changed.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tx0_diagnostics::Finding;
use tx0_fingerprint::Fingerprint;
use tx0_json::{Value, Writer};
use tx0_rule::{FileReport, SUPPRESSION_RULE};

use crate::State;

const HEADER: &str = "tx0 session base v1";

/// Sessions whose directory was not touched for this long are removed.
const KEEP: Duration = Duration::from_hours(3 * 24);

/// The keys of a hook's input that name its session, as clients send them.
pub(crate) const SESSION_KEYS: [&str; 4] = ["session_id", "conversation_id", "trajectory_id", "sessionId"];

/// Where a base comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Before,
    Head,
    Absent,
}

impl Source {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::Head => "head",
            Self::Absent => "absent",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Self::Before, Self::Head, Self::Absent].into_iter().find(|s| s.as_str() == text)
    }
}

/// A file as it was before the agent changed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileBase {
    /// The fingerprint of the content, as [`tx0_check::content_fingerprint`] gives it; `None`
    /// for a file that did not exist.
    pub(crate) fingerprint: Option<Fingerprint>,
    pub(crate) source: Source,
    /// Rule and identity of each finding.
    keys: BTreeSet<(String, Fingerprint)>,
    /// Problems with suppressions are compared by what they say: their identity depends on
    /// where they are.
    problems: BTreeSet<String>,
    /// The syntax errors of the content, so that a file that did not parse before the
    /// session is not reported as broken by the agent.
    pub(crate) syntax_errors: usize,
}

impl FileBase {
    /// The base of a content and its report.
    pub(crate) fn of(fingerprint: Fingerprint, source: Source, report: Option<&FileReport>) -> Self {
        let mut base = Self {
            fingerprint: Some(fingerprint),
            source,
            keys: BTreeSet::new(),
            problems: BTreeSet::new(),
            syntax_errors: 0,
        };
        if let Some(report) = report {
            base.add(report.findings.iter().chain(&report.problems));
            base.syntax_errors = report.syntax_errors;
        }
        base
    }

    /// The base of a file that did not exist.
    pub(crate) fn absent() -> Self {
        Self {
            fingerprint: None,
            source: Source::Absent,
            keys: BTreeSet::new(),
            problems: BTreeSet::new(),
            syntax_errors: 0,
        }
    }

    fn add<'a>(&mut self, findings: impl IntoIterator<Item = &'a Finding>) {
        for finding in findings {
            if finding.rule == SUPPRESSION_RULE {
                self.problems.insert(finding.message.clone());
            } else {
                self.keys.insert((finding.rule.clone(), finding.identity));
            }
        }
    }

    /// Adds the findings of `other`, as those of a file this one was moved from.
    pub(crate) fn take_findings(&mut self, other: &Self) {
        self.keys.extend(other.keys.iter().cloned());
        self.problems.extend(other.problems.iter().cloned());
    }

    /// Whether the base had `finding` already.
    pub(crate) fn had(&self, finding: &Finding) -> bool {
        if finding.rule == SUPPRESSION_RULE {
            self.problems.contains(&finding.message)
        } else {
            self.keys.contains(&(finding.rule.clone(), finding.identity))
        }
    }

    fn encode(&self) -> String {
        let mut w = Writer::new();
        w.begin_object();
        match &self.fingerprint {
            Some(fingerprint) => w.field("fingerprint", &fingerprint.to_hex()),
            None => w.key("fingerprint").null(),
        };
        w.field("source", self.source.as_str());
        w.key("keys").begin_array();
        for (rule, identity) in &self.keys {
            w.string(&format!("{rule} {}", identity.to_hex()));
        }
        w.end_array();
        w.key("problems").begin_array();
        for problem in &self.problems {
            w.string(problem);
        }
        w.end_array();
        w.key("syntax_errors").number(u64::try_from(self.syntax_errors).unwrap_or(u64::MAX));
        w.end_object();
        format!("{HEADER}\n{}\n", w.finish())
    }

    fn decode(text: &str) -> Option<Self> {
        let body = text.strip_prefix(HEADER)?.trim();
        let value = tx0_json::parse(body).ok()?;
        let fingerprint = match value.get("fingerprint")? {
            Value::Null => None,
            other => Some(Fingerprint::from_hex(other.as_str()?)?),
        };
        let source = Source::parse(value.get("source")?.as_str()?)?;
        let mut keys = BTreeSet::new();
        for key in value.get("keys")?.as_array()? {
            let (rule, identity) = key.as_str()?.rsplit_once(' ')?;
            keys.insert((rule.to_owned(), Fingerprint::from_hex(identity)?));
        }
        let problems = value
            .get("problems")?
            .as_array()?
            .iter()
            .map(|p| p.as_str().map(str::to_owned))
            .collect::<Option<_>>()?;
        // Bases written before the count was kept have none.
        let syntax_errors = value
            .get("syntax_errors")
            .and_then(Value::as_u64)
            .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX));
        Some(Self { fingerprint, source, keys, problems, syntax_errors })
    }
}

/// A finding the hook reported to the agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reported {
    pub(crate) rule: String,
    pub(crate) identity: Fingerprint,
    pub(crate) id: String,
}

/// The bases of one session of one tree.
#[derive(Clone, Debug)]
pub(crate) struct Session {
    dir: PathBuf,
}

impl Session {
    /// The session `id` of the tree whose state is `state`. Nothing is written until a base
    /// is.
    pub(crate) fn open(state: &State, id: &str) -> Self {
        let parent = state.last.parent().map_or_else(|| PathBuf::from("."), Path::to_owned).join("sessions");
        let key = Fingerprint::of("tx0 session v1", &id.to_owned());
        Self { dir: parent.join(&key.to_hex()[..20]) }
    }

    fn path_of(&self, path: &str) -> PathBuf {
        let key = Fingerprint::of("tx0 session file v1", &path.to_owned());
        self.dir.join(&key.to_hex()[..24])
    }

    /// The base of `path` (relative to the root), if the session has one.
    pub(crate) fn get(&self, path: &str) -> Option<FileBase> {
        FileBase::decode(&fs::read_to_string(self.path_of(path)).ok()?)
    }

    /// Records `base` for `path` unless the session has one, and returns the one that holds.
    /// Failing to write is not an error: the base then lives for this call only.
    pub(crate) fn put(&self, path: &str, base: FileBase) -> FileBase {
        if let Some(existing) = self.get(path) {
            return existing;
        }
        if !self.dir.is_dir() {
            if fs::create_dir_all(&self.dir).is_err() {
                return base;
            }
            prune(self.dir.parent());
        }
        let target = self.path_of(path);
        let temp = self.dir.join(format!(".{}-{}", std::process::id(), unique()));
        let written = fs::File::create_new(&temp).and_then(|mut f| f.write_all(base.encode().as_bytes()));
        // A link fails when the name exists: the first base written stays.
        let linked = written.and_then(|()| fs::hard_link(&temp, &target));
        let _ = fs::remove_file(&temp);
        if linked.is_err() {
            return self.get(path).unwrap_or(base);
        }
        base
    }

    /// The file of the session for `kind` and `name`: what was reported in a file, a mark,
    /// or the time a shell command started. The names of bases are 24 hex digits and never
    /// start with a letter and a dash.
    fn named(&self, kind: char, name: &str) -> PathBuf {
        let key = Fingerprint::of("tx0 session name v1", &name.to_owned());
        self.dir.join(format!("{kind}-{}", &key.to_hex()[..24]))
    }

    /// The findings last reported in `path` that the session told the agent about: rule,
    /// identity and id of each.
    pub(crate) fn reported(&self, path: &str) -> Vec<Reported> {
        let Ok(text) = fs::read_to_string(self.named('r', path)) else { return Vec::new() };
        // The first line is the path.
        text.lines()
            .skip(1)
            .filter_map(|line| {
                let mut parts = line.splitn(3, ' ');
                let (id, identity, rule) = (parts.next()?, parts.next()?, parts.next()?);
                Some(Reported {
                    rule: rule.to_owned(),
                    identity: Fingerprint::from_hex(identity)?,
                    id: id.to_owned(),
                })
            })
            .collect()
    }

    /// Records what was reported in `path` now, replacing what was before. Failing to write
    /// only means a fix later goes unmentioned.
    pub(crate) fn set_reported(&self, path: &str, reported: &[Reported]) {
        let file = self.named('r', path);
        if reported.is_empty() {
            let _ = fs::remove_file(file);
            return;
        }
        let mut text = format!("{path}\n");
        for r in reported {
            let _ = writeln!(text, "{} {} {}", r.id, r.identity.to_hex(), r.rule);
        }
        if fs::create_dir_all(&self.dir).is_ok() {
            let _ = crate::atomic::replace(&file, text.as_bytes(), false);
        }
    }

    /// The files in which something reported is not known to be gone.
    pub(crate) fn reported_paths(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.dir) else { return Vec::new() };
        entries
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("r-"))
            .filter_map(|e| fs::read_to_string(e.path()).ok()?.lines().next().map(str::to_owned))
            .collect()
    }

    /// Whether this is the first time the session asks for `mark`; it is set by asking.
    pub(crate) fn first_time(&self, mark: &str) -> bool {
        fs::create_dir_all(&self.dir).is_ok() && fs::File::create_new(self.named('m', mark)).is_ok()
    }

    /// Notes that a shell command `call` is about to run, by the time of a file of its own.
    pub(crate) fn start_command(&self, call: &str) {
        if !self.dir.is_dir() {
            if fs::create_dir_all(&self.dir).is_err() {
                return;
            }
            prune(self.dir.parent());
        }
        let _ = fs::File::create(self.named('s', call));
    }

    /// When the shell command `call` started, as the file system saw it, if a hook noted it;
    /// the note is used up.
    pub(crate) fn command_started(&self, call: &str) -> Option<SystemTime> {
        let file = self.named('s', call);
        let started = fs::metadata(&file).and_then(|m| m.modified()).ok()?;
        let _ = fs::remove_file(file);
        Some(started)
    }

    /// The commit the session started from, when it was recorded.
    pub(crate) fn head(&self) -> Option<String> {
        let text = fs::read_to_string(self.dir.join("head")).ok()?;
        let head = text.trim();
        (!head.is_empty()).then(|| head.to_owned())
    }

    /// Records the commit the session starts from, unless one is recorded.
    pub(crate) fn set_head(&self, head: &str) {
        if self.head().is_some() || fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let _ = fs::File::create_new(self.dir.join("head")).and_then(|mut f| writeln!(f, "{head}"));
    }
}

fn unique() -> u64 {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Removes the sessions in `dir` that were not used for [`KEEP`].
fn prune(dir: Option<&Path>) {
    let Some(entries) = dir.and_then(|d| fs::read_dir(d).ok()) else { return };
    let now = SystemTime::now();
    for entry in entries.filter_map(Result::ok) {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > KEEP);
        if old {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// The session id of a hook's input, else of `TX0_SESSION`.
pub(crate) fn id_of(input: Option<&Value>) -> Option<String> {
    let from_input = input.and_then(|value| {
        SESSION_KEYS.iter().find_map(|key| value.get(key).and_then(Value::as_str)).map(str::to_owned)
    });
    from_input.or_else(|| std::env::var("TX0_SESSION").ok()).filter(|id| !id.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::{FileBase, Source};
    use tx0_fingerprint::Fingerprint;

    #[test]
    fn bases_survive_encoding() {
        let mut base = FileBase::of(Fingerprint::of("t", &1u8), Source::Before, None);
        base.keys.insert(("tx0/go:x".into(), Fingerprint::of("t", &2u8)));
        base.problems.insert("a \"quoted\" problem".into());
        assert_eq!(FileBase::decode(&base.encode()), Some(base));
        let absent = FileBase::absent();
        assert_eq!(FileBase::decode(&absent.encode()), Some(absent));
        assert_eq!(FileBase::decode("tx0 session base v0\n{}"), None);
    }
}
