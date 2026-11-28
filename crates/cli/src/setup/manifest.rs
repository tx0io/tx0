//! What `tx0 setup` wrote, in `.tx0/setup.json`, and how `tx0 setup --undo` takes it back.
//!
//! For each file the manifest keeps the content before and after. Undo restores the
//! content before when the file is as setup left it. When someone changed the file since,
//! undo removes only the text setup inserted, and leaves a file alone if even that was
//! changed. Files setup created are removed only while unchanged, and directories only
//! while empty.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tx0_json::{Value, Writer};

use super::plan::{FileEdit, shown};
use crate::Error;

pub(crate) const DIR: &str = ".tx0";
pub(crate) const FILE: &str = ".tx0/setup.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) path: PathBuf,
    /// The content before setup first changed the file; `None` when setup created it.
    pub(crate) before: Option<String>,
    pub(crate) after: String,
    /// The pieces of text setup inserted, in order.
    pub(crate) fragments: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Manifest {
    /// The items set up, by key.
    pub(crate) items: Vec<String>,
    pub(crate) files: Vec<Entry>,
    /// Directories setup created, outermost first.
    pub(crate) dirs: Vec<PathBuf>,
}

impl Manifest {
    /// The manifest of `root`, empty if there is none.
    pub(crate) fn load(root: &Path) -> Result<Self, Error> {
        let path = root.join(FILE);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(Error::Io(path, e)),
        };
        let invalid = |what: &str| Error::Invalid(format!("{}: {what}", path.display()));
        let value = tx0_json::parse(&text).map_err(|e| invalid(&e.to_string()))?;
        let strings = |value: Option<&Value>| -> Vec<String> {
            value
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                .unwrap_or_default()
        };
        let resolve = |p: &str| {
            let p = PathBuf::from(p);
            if p.is_absolute() { p } else { root.join(p) }
        };
        let mut files = Vec::new();
        for entry in value.get("files").and_then(Value::as_array).unwrap_or_default() {
            let path =
                entry.get("path").and_then(Value::as_str).ok_or_else(|| invalid("a file without a path"))?;
            files.push(Entry {
                path: resolve(path),
                before: entry.get("before").and_then(Value::as_str).map(str::to_owned),
                after: entry.get("after").and_then(Value::as_str).unwrap_or_default().to_owned(),
                fragments: strings(entry.get("fragments")),
            });
        }
        Ok(Self {
            items: strings(value.get("items")),
            files,
            dirs: strings(value.get("dirs")).iter().map(|d| resolve(d)).collect(),
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.files.is_empty() && self.dirs.is_empty()
    }

    /// Whether setup created `path` with exactly `content`.
    pub(crate) fn wrote(&self, path: &Path, content: &str) -> bool {
        self.files.iter().any(|e| e.path == path && e.before.is_none() && e.after == content)
    }

    /// Records a change that was written.
    pub(crate) fn record(&mut self, change: &FileEdit) {
        if let Some(entry) = self.files.iter_mut().find(|e| e.path == change.path) {
            entry.after.clone_from(&change.after);
            if entry.before.is_some() {
                entry.fragments.extend(change.fragments.iter().cloned());
            }
            return;
        }
        self.files.push(Entry {
            path: change.path.clone(),
            before: change.before.clone(),
            after: change.after.clone(),
            fragments: change.fragments.clone(),
        });
    }

    pub(crate) fn record_item(&mut self, key: &str) {
        if !self.items.iter().any(|k| k == key) {
            self.items.push(key.to_owned());
        }
    }

    pub(crate) fn save(&self, root: &Path) -> Result<(), Error> {
        let relative = |p: &Path| p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/");
        let mut w = Writer::new();
        w.begin_object().key("version").number(1);
        w.key("items").begin_array();
        for item in &self.items {
            w.string(item);
        }
        w.end_array().key("files").begin_array();
        for entry in &self.files {
            w.begin_object().field("path", &relative(&entry.path));
            if let Some(before) = &entry.before {
                w.field("before", before);
            }
            w.field("after", &entry.after).key("fragments").begin_array();
            for fragment in &entry.fragments {
                w.string(fragment);
            }
            w.end_array().end_object();
        }
        w.end_array().key("dirs").begin_array();
        for dir in &self.dirs {
            w.string(&relative(dir));
        }
        w.end_array().end_object();
        let path = root.join(FILE);
        let dir = root.join(DIR);
        if !dir.is_dir() {
            fs::create_dir_all(&dir).map_err(|e| Error::Io(dir.clone(), e))?;
            // The manifest belongs to this machine: it names files in the home directory.
            fs::write(dir.join(".gitignore"), "*\n").map_err(|e| Error::Io(dir.join(".gitignore"), e))?;
        }
        let mut text = w.finish();
        text.push('\n');
        crate::atomic::replace(&path, text.as_bytes(), false).map_err(|e| Error::Io(path, e))
    }
}

/// Writes a change, creating the directories it needs and recording them.
pub(crate) fn write(change: &FileEdit, manifest: &mut Manifest) -> Result<(), String> {
    let current = match fs::read_to_string(&change.path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", shown(&change.path))),
    };
    if current != change.before {
        return Err(format!("{} changed while setup ran; left alone", shown(&change.path)));
    }
    if let Some(parent) = change.path.parent() {
        let missing: Vec<PathBuf> =
            parent.ancestors().take_while(|d| !d.exists()).map(Path::to_owned).collect();
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", shown(parent)))?;
        for dir in missing.into_iter().rev() {
            if !manifest.dirs.contains(&dir) {
                manifest.dirs.push(dir);
            }
        }
    }
    let written = if current.is_some() {
        crate::atomic::replace(&change.path, change.after.as_bytes(), true)
    } else {
        fs::write(&change.path, &change.after)
    };
    written.map_err(|e| format!("{}: {e}", shown(&change.path)))?;
    #[cfg(unix)]
    if change.executable {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&change.path, fs::Permissions::from_mode(0o755));
    }
    manifest.record(change);
    Ok(())
}

/// What undo did with one file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Undone {
    Restored,
    Removed,
    /// Changed since; only setup's own text was taken out.
    Extracted,
    /// Changed since in a way that leaves setup's text unclear; not touched.
    Kept(String),
    Missing,
}

/// Takes back what the manifest records, the last change first.
pub(crate) fn undo(root: &Path, manifest: &Manifest) -> Vec<(PathBuf, Undone)> {
    let mut report = Vec::new();
    for entry in manifest.files.iter().rev() {
        report.push((entry.path.clone(), undo_file(entry)));
    }
    let _ = fs::remove_file(root.join(FILE));
    let ignore = root.join(DIR).join(".gitignore");
    if fs::read_to_string(&ignore).is_ok_and(|t| t == "*\n") {
        let _ = fs::remove_file(ignore);
    }
    let _ = fs::remove_dir(root.join(DIR));
    for dir in manifest.dirs.iter().rev() {
        // Only empty directories go; anything someone put there keeps its directory.
        let _ = fs::remove_dir(dir);
    }
    report
}

fn undo_file(entry: &Entry) -> Undone {
    let Ok(current) = fs::read_to_string(&entry.path) else { return Undone::Missing };
    let write = |text: &str| crate::atomic::replace(&entry.path, text.as_bytes(), true);
    match &entry.before {
        None if current == entry.after => match fs::remove_file(&entry.path) {
            Ok(()) => Undone::Removed,
            Err(e) => Undone::Kept(e.to_string()),
        },
        None => Undone::Kept("changed since setup created it".to_owned()),
        Some(before) if current == entry.after => match write(before) {
            Ok(()) => Undone::Restored,
            Err(e) => Undone::Kept(e.to_string()),
        },
        Some(_) => {
            let mut text = current.clone();
            for fragment in entry.fragments.iter().rev() {
                if text.matches(fragment.as_str()).count() != 1 {
                    return Undone::Kept("changed since setup; remove the tx0 entry by hand".to_owned());
                }
                text = text.replacen(fragment.as_str(), "", 1);
            }
            if entry.fragments.is_empty() {
                return Undone::Kept("changed since setup".to_owned());
            }
            match write(&text) {
                Ok(()) => Undone::Extracted,
                Err(e) => Undone::Kept(e.to_string()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Manifest, Undone, undo, write};
    use crate::setup::plan::FileEdit;
    use std::fs;

    #[test]
    fn a_manifest_is_saved_and_loaded() {
        let dir = tx0_testkit::TempDir::new();
        let root = dir.path();
        let mut manifest = Manifest::default();
        manifest.record_item("claude-code");
        let change = FileEdit {
            path: root.join("a/b.json"),
            before: None,
            after: "{}\n".into(),
            fragments: Vec::new(),
            what: "test",
            executable: false,
        };
        write(&change, &mut manifest).unwrap();
        manifest.save(root).unwrap();
        let loaded = Manifest::load(root).unwrap();
        assert_eq!(loaded, manifest);
        assert_eq!(loaded.dirs, [root.join("a")]);
        assert_eq!(fs::read_to_string(root.join(".tx0/.gitignore")).unwrap(), "*\n");
        let report = undo(root, &loaded);
        assert_eq!(report, [(root.join("a/b.json"), Undone::Removed)]);
        assert!(!root.join("a").exists() && !root.join(".tx0").exists());
    }

    #[test]
    fn undo_takes_out_only_its_own_text_from_a_file_changed_since() {
        let dir = tx0_testkit::TempDir::new();
        let root = dir.path();
        let path = root.join("c.md");
        fs::write(&path, "mine\n").unwrap();
        let mut manifest = Manifest::default();
        let change = FileEdit {
            path: path.clone(),
            before: Some("mine\n".into()),
            after: "mine\n\nours\n".into(),
            fragments: vec!["\nours\n".into()],
            what: "test",
            executable: false,
        };
        write(&change, &mut manifest).unwrap();
        fs::write(&path, "mine, edited\n\nours\nmore\n").unwrap();
        let report = undo(root, &manifest);
        assert_eq!(report[0].1, Undone::Extracted);
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine, edited\nmore\n");
        assert!(write(&change, &mut manifest).is_err(), "a file that changed meanwhile is not written");
    }
}
