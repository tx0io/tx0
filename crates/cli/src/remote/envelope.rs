//! The report `tx0 push` sends: version 1 of `application/vnd.tx0.report+json`, as a
//! snapshot of every finding or as a delta against a report the server holds.
//!
//! Findings are the objects of `tx0 check --format json`, unchanged. A finding is keyed by
//! its identity and path. A delta lists the findings added and removed against the base, the
//! findings whose location or message changed, and `state_digest`, the SHA-256 of the sorted
//! lines `identity SP path LF` of the whole set after the delta, so the server can tell
//! whether its base and the client's agree.
//!
//! To build a delta the client needs the set of the base. After every push it keeps the
//! keys of what it sent, with a fingerprint of each finding, under the id of the analysis
//! the server made of it; a later push can then send a delta when the server names one of
//! those analyses as its base.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use tx0_fingerprint::Fingerprint;
use tx0_json::Writer;

use super::git::GitContext;
use super::snippets::{Policy, Snippet};
use crate::last::Entry;

/// How many pushed sets are kept per server and project.
const KEPT: usize = 20;

/// `sha256:` and the SHA-256 of the sorted lines `identity SP path LF`.
pub(crate) fn state_digest<'a>(keys: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    let mut lines: Vec<String> = keys.map(|(identity, path)| format!("{identity} {path}\n")).collect();
    lines.sort_unstable();
    lines.dedup();
    format!("sha256:{}", tx0_net::hex(&tx0_net::sha256(lines.concat().as_bytes())))
}

/// The findings with distinct keys, the first of each.
pub(crate) fn unique(entries: &[Entry]) -> Vec<&Entry> {
    let mut seen = BTreeSet::new();
    entries.iter().filter(|e| seen.insert((e.identity.as_str(), e.gone.path.as_str()))).collect()
}

/// What was sent in a push: the key of each finding with a fingerprint of the finding.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pushed {
    pub(crate) digest: String,
    pub(crate) entries: BTreeMap<(String, String), String>,
}

const PUSHED_HEADER: &str = "tx0 pushed v1 ";

impl Pushed {
    pub(crate) fn of(findings: &[&Entry]) -> Self {
        let entries: BTreeMap<(String, String), String> =
            findings.iter().map(|e| ((e.identity.clone(), e.gone.path.clone()), finding_hash(e))).collect();
        let digest = state_digest(entries.keys().map(|(i, p)| (i.as_str(), p.as_str())));
        Self { digest, entries }
    }

    pub(crate) fn encode(&self) -> String {
        let mut out = format!("{PUSHED_HEADER}{}\n", self.digest);
        for ((identity, path), hash) in &self.entries {
            let _ = writeln!(out, "{identity} {hash} {path}");
        }
        out
    }

    pub(crate) fn decode(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let digest = lines.next()?.strip_prefix(PUSHED_HEADER)?.to_owned();
        let mut entries = BTreeMap::new();
        for line in lines {
            let mut parts = line.splitn(3, ' ');
            let (identity, hash, path) = (parts.next()?, parts.next()?, parts.next()?);
            entries.insert((identity.to_owned(), path.to_owned()), hash.to_owned());
        }
        let decoded = Self { digest, entries };
        // A damaged file must not become the base of a delta.
        (state_digest(decoded.entries.keys().map(|(i, p)| (i.as_str(), p.as_str()))) == decoded.digest)
            .then_some(decoded)
    }
}

fn finding_hash(entry: &Entry) -> String {
    Fingerprint::of_bytes("tx0 pushed finding v1", entry.json.as_bytes()).to_hex()[..32].to_owned()
}

/// The difference of the current findings against a pushed set.
#[derive(Debug, Default)]
pub(crate) struct Delta<'a> {
    pub(crate) added: Vec<&'a Entry>,
    pub(crate) removed: Vec<(String, String)>,
    pub(crate) moved: Vec<&'a Entry>,
    pub(crate) state_digest: String,
}

pub(crate) fn delta<'a>(base: &Pushed, current: &[&'a Entry]) -> Delta<'a> {
    let mut out = Delta::default();
    let mut keys = BTreeSet::new();
    for &entry in current {
        let key = (entry.identity.clone(), entry.gone.path.clone());
        match base.entries.get(&key) {
            None => out.added.push(entry),
            Some(hash) if *hash != finding_hash(entry) => out.moved.push(entry),
            Some(_) => {}
        }
        keys.insert(key);
    }
    out.removed = base.entries.keys().filter(|k| !keys.contains(*k)).cloned().collect();
    out.state_digest = state_digest(keys.iter().map(|(i, p)| (i.as_str(), p.as_str())));
    out
}

/// Where the pushed sets of a server and project are kept.
pub(crate) fn pushed_dir(cache: &Path, server: &str, project: &str) -> PathBuf {
    let key = Fingerprint::of_bytes("tx0 push state v1", format!("{server}\n{project}").as_bytes());
    cache.join("push").join(&key.to_hex()[..20])
}

/// The set pushed as analysis `id`, if this machine pushed it and it has `digest`.
pub(crate) fn load_pushed(dir: &Path, id: &str, digest: &str) -> Option<Pushed> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let pushed = Pushed::decode(&fs::read_to_string(dir.join(id)).ok()?)?;
    (pushed.digest == digest).then_some(pushed)
}

/// Keeps the set pushed as analysis `id`, and forgets the oldest beyond [`KEPT`]. It only
/// saves work later, so failures are ignored.
pub(crate) fn save_pushed(dir: &Path, id: &str, pushed: &Pushed) {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) || fs::create_dir_all(dir).is_err() {
        return;
    }
    let _ = crate::atomic::replace(&dir.join(id), pushed.encode().as_bytes(), false);
    let Ok(listing) = fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = listing
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit())))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() > KEPT {
        files.sort();
        for (_, path) in &files[..files.len() - KEPT] {
            let _ = fs::remove_file(path);
        }
    }
}

/// A rule as the report describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RuleMeta {
    pub(crate) id: String,
    pub(crate) tier: String,
    pub(crate) level: String,
    pub(crate) tags: Vec<String>,
    pub(crate) summary: String,
    pub(crate) version: u32,
}

/// Totals of `tx0 metrics` that the server shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Metrics {
    pub(crate) files: u64,
    pub(crate) lines: u64,
    pub(crate) code: u64,
    pub(crate) functions: u64,
    pub(crate) complexity_max: u32,
}

/// The findings of a report.
#[derive(Debug)]
pub(crate) enum Body<'a> {
    Snapshot(Vec<&'a Entry>),
    Delta { base: String, base_commit: Option<String>, delta: Delta<'a> },
}

/// Everything a report says.
#[derive(Debug)]
pub(crate) struct Envelope<'a> {
    pub(crate) tool_version: String,
    pub(crate) config_digest: String,
    pub(crate) project: String,
    pub(crate) git: Option<GitContext>,
    pub(crate) tree: Option<(String, u64)>,
    pub(crate) created_at: String,
    pub(crate) policy: Policy,
    pub(crate) rules: Vec<RuleMeta>,
    /// Counts of every finding after the push, by level, and the files with findings.
    pub(crate) counts: Counts,
    /// The failed conditions of the gate of `tx0.toml`, when it has one.
    pub(crate) gate: Option<Vec<String>>,
    pub(crate) metrics: Option<Metrics>,
    pub(crate) body: Body<'a>,
    pub(crate) snippets: Vec<Snippet>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) errors: u64,
    pub(crate) warnings: u64,
    pub(crate) notes: u64,
    pub(crate) files: u64,
}

impl Counts {
    pub(crate) fn of(findings: &[&Entry]) -> Self {
        use tx0_diagnostics::Severity;
        let count = |level: Severity| findings.iter().filter(|e| e.severity == level).count() as u64;
        let files: BTreeSet<&str> = findings.iter().map(|e| e.gone.path.as_str()).collect();
        Self {
            errors: count(Severity::Error),
            warnings: count(Severity::Warning),
            notes: count(Severity::Note),
            files: files.len() as u64,
        }
    }

    pub(crate) fn total(self) -> u64 {
        self.errors + self.warnings + self.notes
    }
}

impl Envelope<'_> {
    pub(crate) fn kind(&self) -> &'static str {
        match self.body {
            Body::Snapshot(_) => "snapshot",
            Body::Delta { .. } => "delta",
        }
    }

    pub(crate) fn to_json(&self) -> String {
        let mut w = Writer::new();
        w.begin_object().field("format", "tx0-report").field_number("version", 1).field("kind", self.kind());
        w.field_number("identity_version", tx0_diagnostics::IDENTITY_VERSION);
        w.key("tool").begin_object().field("name", "tx0").field("version", &self.tool_version);
        w.field("config_digest", &self.config_digest).end_object();
        w.field("project", &self.project);
        if let Some(git) = &self.git {
            w.key("git");
            git.write(&mut w);
        }
        if let Some((root, files)) = &self.tree {
            w.key("tree").begin_object().field("root", root).field_number("files", *files).end_object();
        }
        w.field("created_at", &self.created_at);
        w.key("policy").begin_object().field("level", self.policy.level.as_str());
        w.field_number("context_lines", u64::from(self.policy.context_lines));
        w.key("security_snippets").boolean(self.policy.security_snippets).end_object();
        w.key("rules").begin_array();
        for rule in &self.rules {
            w.begin_object().field("id", &rule.id).field("tier", &rule.tier).field("level", &rule.level);
            w.key("tags").begin_array();
            for tag in &rule.tags {
                w.string(tag);
            }
            w.end_array().field("summary", &rule.summary).field_number("version", u64::from(rule.version));
            w.end_object();
        }
        w.end_array();
        match &self.body {
            Body::Snapshot(findings) => {
                w.key("findings").begin_array();
                for entry in findings {
                    w.raw(&entry.json);
                }
                w.end_array();
            }
            Body::Delta { base, base_commit, delta } => {
                w.key("base").begin_object().field("analysis_id", base);
                if let Some(commit) = base_commit {
                    w.field("commit", commit);
                }
                w.end_object();
                w.key("added").begin_array();
                for entry in &delta.added {
                    w.raw(&entry.json);
                }
                w.end_array().key("removed").begin_array();
                for (identity, path) in &delta.removed {
                    w.begin_object().field("identity", identity).field("path", path).end_object();
                }
                w.end_array().key("moved").begin_array();
                for entry in &delta.moved {
                    w.raw(&entry.json);
                }
                w.end_array().field("state_digest", &delta.state_digest);
            }
        }
        let c = self.counts;
        w.key("summary").begin_object().field_number("findings", c.total()).field_number("errors", c.errors);
        w.field_number("warnings", c.warnings).field_number("notes", c.notes).field_number("files", c.files);
        w.end_object();
        if let Some(failed) = &self.gate {
            w.key("gate").begin_object().key("passed").boolean(failed.is_empty());
            w.key("failed").begin_array();
            for condition in failed {
                w.string(condition);
            }
            w.end_array().key("conditions").begin_array().end_array().end_object();
        }
        if let Some(m) = &self.metrics {
            w.key("metrics").begin_object().field_number("files", m.files).field_number("lines", m.lines);
            w.field_number("code", m.code).field_number("functions", m.functions);
            w.field_number("complexity_max", u64::from(m.complexity_max)).end_object();
        }
        w.key("snippets").begin_array();
        for s in &self.snippets {
            w.begin_object().field("identity", &s.identity).field("path", &s.path).field("kind", s.kind);
            w.field_number("start_line", u64::from(s.start_line)).field("text", &s.text);
            w.key("redacted").boolean(s.redacted).end_object();
        }
        w.end_array();
        w.end_object();
        w.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tx0_diagnostics::{Gone, Severity};
    use tx0_json::Value;

    fn entry(identity: char, path: &str, line: u32) -> Entry {
        let identity: String = std::iter::repeat_n(identity, 64).collect();
        let json = format!(
            r#"{{"id":"X","rule":"tx0/go:r","severity":"warning","path":"{path}","message":"m","identity":"{identity}","range":{{"start_offset":0,"end_offset":1,"start_line":{line},"start_column":1,"end_line":{line},"end_column":2}},"labels":[],"notes":[],"fix":null}}"#
        );
        Entry {
            identity,
            severity: Severity::Warning,
            gone: Gone {
                id: "X".into(),
                rule: "tx0/go:r".into(),
                path: path.into(),
                line,
                column: 1,
                message: "m".into(),
            },
            json,
        }
    }

    #[test]
    fn digest_is_the_servers() {
        // The value the server computes for the same lines, `aa x` and `bb y`.
        let lines = "aa x\nbb y\n";
        let want = format!("sha256:{}", tx0_net::hex(&tx0_net::sha256(lines.as_bytes())));
        assert_eq!(state_digest([("bb", "y"), ("aa", "x")].into_iter()), want);
        assert_eq!(state_digest([("aa", "x"), ("bb", "y"), ("aa", "x")].into_iter()), want);
        assert_eq!(
            state_digest(std::iter::empty()),
            "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn delta_adds_removes_and_moves() {
        let base_entries = [entry('a', "a.go", 1), entry('b', "b.go", 2), entry('c', "c.go", 3)];
        let base = Pushed::of(&unique(&base_entries));
        let now =
            [entry('a', "a.go", 1), entry('b', "b.go", 5), entry('d', "d.go", 1), entry('d', "d.go", 9)];
        let current = unique(&now);
        assert_eq!(current.len(), 3, "the second finding with the same key is dropped");
        let d = delta(&base, &current);
        assert_eq!(d.added.iter().map(|e| e.gone.path.as_str()).collect::<Vec<_>>(), ["d.go"]);
        assert_eq!(d.moved.iter().map(|e| e.gone.path.as_str()).collect::<Vec<_>>(), ["b.go"]);
        assert_eq!(d.removed, [("c".repeat(64), "c.go".to_owned())]);
        assert_eq!(d.state_digest, Pushed::of(&current).digest);
        let same = delta(&base, &unique(&base_entries));
        assert!(same.added.is_empty() && same.moved.is_empty() && same.removed.is_empty());
        assert_eq!(same.state_digest, base.digest);
    }

    #[test]
    fn pushed_sets_round_trip_and_reject_damage() {
        let entries = [entry('a', "dir/a file.go", 1), entry('b', "b.go", 2)];
        let pushed = Pushed::of(&unique(&entries));
        let text = pushed.encode();
        assert_eq!(Pushed::decode(&text), Some(pushed.clone()));
        assert_eq!(Pushed::decode(&text.replace("b.go", "c.go")), None);
        let dir = std::env::temp_dir().join(format!("tx0-pushed-{}", std::process::id()));
        save_pushed(&dir, "17", &pushed);
        assert_eq!(load_pushed(&dir, "17", &pushed.digest), Some(pushed.clone()));
        assert_eq!(load_pushed(&dir, "17", "sha256:00"), None);
        assert_eq!(load_pushed(&dir, "../17", &pushed.digest), None);
        for id in 0..25 {
            save_pushed(&dir, &format!("{}", 100 + id), &pushed);
        }
        assert_eq!(fs::read_dir(&dir).unwrap().count(), KEPT);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn envelopes_are_valid_json() {
        let entries = [entry('a', "a.go", 1), entry('b', "b.go", 2)];
        let findings = unique(&entries);
        let envelope = Envelope {
            tool_version: "1.0.0".into(),
            config_digest: "b3:00".into(),
            project: "acme/app".into(),
            git: None,
            tree: Some(("b3:11".into(), 4)),
            created_at: "2026-11-28T10:00:00Z".into(),
            policy: Policy::default(),
            rules: vec![RuleMeta {
                id: "tx0/go:r".into(),
                tier: "default".into(),
                level: "warning".into(),
                tags: vec!["bug".into()],
                summary: "s".into(),
                version: 1,
            }],
            counts: Counts::of(&findings),
            gate: Some(vec!["warnings 2 > 0".into()]),
            metrics: Some(Metrics { files: 2, lines: 10, code: 8, functions: 1, complexity_max: 2 }),
            body: Body::Snapshot(findings.clone()),
            snippets: Vec::new(),
        };
        let value = tx0_json::parse(&envelope.to_json()).unwrap();
        assert_eq!(value.get("kind").and_then(Value::as_str), Some("snapshot"));
        assert_eq!(value.get("identity_version").and_then(Value::as_u64), Some(1));
        assert_eq!(value.get("findings").and_then(Value::as_array).map(<[_]>::len), Some(2));
        assert_eq!(value.get("summary").and_then(|s| s.get("warnings")).and_then(Value::as_u64), Some(2));
        let base = Pushed::of(&findings[..1]);
        let delta_envelope = Envelope {
            body: Body::Delta { base: "7".into(), base_commit: None, delta: delta(&base, &findings) },
            ..envelope
        };
        let value = tx0_json::parse(&delta_envelope.to_json()).unwrap();
        assert_eq!(value.get("kind").and_then(Value::as_str), Some("delta"));
        assert_eq!(value.get("added").and_then(Value::as_array).map(<[_]>::len), Some(1));
        assert!(value.get("findings").is_none());
        assert!(value.get("state_digest").and_then(Value::as_str).unwrap().starts_with("sha256:"));
    }
}
