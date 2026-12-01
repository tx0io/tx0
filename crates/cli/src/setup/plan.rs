//! The plan of `tx0 setup`: one item per thing it sets up, each with the files it writes.
//!
//! Every item is a list of [`clients::Change`]s, the same changes `tx0 init --agents` makes,
//! computed against the files as they are. An item whose files already say what it would
//! write is done, so a second run plans nothing.

use std::fs;
use std::path::{Path, PathBuf};

use super::content;
use super::detect::{Editor, Found, Hooks, Host, lefthook_file};
use super::manifest::Manifest;
use crate::clients::{self, Change, Edit, Probe, Scope};

/// A change of one file, as computed from its content now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileEdit {
    pub(crate) path: PathBuf,
    /// The content before, `None` for a new file.
    pub(crate) before: Option<String>,
    pub(crate) after: String,
    /// The pieces of text inserted into an existing file, which undo removes when the file
    /// changed in other places since.
    pub(crate) fragments: Vec<String>,
    /// What the change does, in a few words.
    pub(crate) what: &'static str,
    pub(crate) executable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    /// There is something to write.
    Todo,
    /// Everything is in place already.
    Done,
    /// It cannot be done without changing what someone wrote; the notes say why.
    Blocked,
}

#[derive(Clone, Debug)]
pub(crate) struct Item {
    /// The name for `--skip`.
    pub(crate) key: &'static str,
    pub(crate) title: String,
    /// What the item sets tx0 up for, for the summary at the end; empty for supporting
    /// items such as the configuration.
    pub(crate) target: Option<String>,
    pub(crate) changes: Vec<FileEdit>,
    pub(crate) notes: Vec<String>,
    pub(crate) state: State,
}

/// Collects the changes of one item.
pub(crate) struct Builder<'a> {
    item: Item,
    manifest: &'a Manifest,
    probe: &'a Probe,
}

impl<'a> Builder<'a> {
    pub(crate) fn new(
        key: &'static str,
        title: impl Into<String>,
        target: Option<&str>,
        manifest: &'a Manifest,
        probe: &'a Probe,
    ) -> Self {
        let item = Item {
            key,
            title: title.into(),
            target: target.map(str::to_owned),
            changes: Vec::new(),
            notes: Vec::new(),
            state: State::Done,
        };
        Self { item, manifest, probe }
    }

    pub(crate) fn block(&mut self, note: String) {
        self.item.notes.push(note);
        self.item.state = State::Blocked;
    }

    pub(crate) fn note(&mut self, note: String) {
        self.item.notes.push(note);
    }

    /// The file of `change` as it is now, or why it cannot be read.
    fn current(&self, change: &clients::Change) -> Result<(PathBuf, Option<String>), String> {
        let path = change.file(self.probe).ok_or_else(|| format!("no directory for {}", change.path))?;
        let old = read(&path)?;
        Ok((path, old))
    }

    /// Whether `change` has nothing to do.
    pub(crate) fn done(&self, change: &clients::Change) -> bool {
        self.current(change).is_ok_and(|(_, old)| change.apply(old.as_deref()) == Ok(None))
    }

    /// Adds `change`, computed from its file as it is now. A file that cannot be changed
    /// safely blocks the item. A file setup created and nobody changed since is replaced
    /// by its new version.
    pub(crate) fn change(&mut self, change: &clients::Change) -> bool {
        let (path, old) = match self.current(change) {
            Ok(found) => found,
            Err(note) => {
                self.block(note);
                return false;
            }
        };
        let applied = match change.applied(old.as_deref()) {
            Ok(None) => return false,
            Ok(Some(applied)) => applied,
            Err(why) => match (&change.edit, &old) {
                (Edit::NewFile { content, executable }, Some(old)) if self.manifest.wrote(&path, old) => {
                    clients::Applied { text: content.clone(), inserted: Vec::new(), executable: *executable }
                }
                _ => {
                    self.block(format!("{}: {why}; left alone", shown(&path)));
                    return false;
                }
            },
        };
        self.item.changes.push(FileEdit {
            path,
            fragments: if old.is_some() { applied.inserted } else { Vec::new() },
            before: old,
            after: applied.text,
            what: change.what,
            executable: applied.executable,
        });
        true
    }

    pub(crate) fn finish(mut self) -> Item {
        if self.item.state != State::Blocked && !self.item.changes.is_empty() {
            self.item.state = State::Todo;
        }
        self.item
    }
}

/// The content of a file, `None` if it does not exist.
fn read(path: &Path) -> Result<Option<String>, String> {
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| format!("{} is not UTF-8 text; left alone", shown(path))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", shown(path))),
    }
}

/// A path as the output shows it: `~/...` under the home directory, with `/` between the
/// names on every system, as paths in the repository are shown.
pub(crate) fn shown(path: &Path) -> String {
    if let Some(home) =
        std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
        && let Ok(rest) = path.strip_prefix(&home)
    {
        let names: Vec<_> = rest.iter().map(|name| name.to_string_lossy()).collect();
        return format!("~/{}", names.join("/"));
    }
    path.display().to_string()
}

/// What the plan covers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cover {
    /// Only the coding agents and their section of AGENTS.md, as `tx0 init --agents`.
    pub(crate) agents_only: bool,
    /// Files outside the repository are written; otherwise they are only listed.
    pub(crate) user_files: bool,
}

/// Every item for what was found, in the order they are shown.
pub(crate) fn plan(found: &Found, manifest: &Manifest, cover: Cover) -> Vec<Item> {
    let root = &found.root;
    let probe = &found.probe;
    let new = |key, title: &str, target: Option<&str>| Builder::new(key, title, target, manifest, probe);
    let mut items = Vec::new();
    if !cover.agents_only && !root.join(crate::check::CONFIG_FILE).exists() && !found.vendored.is_empty() {
        let mut b = new("config", "tx0.toml that leaves out vendored code", None);
        let list: Vec<String> = found.vendored.iter().map(|d| format!("\"{d}/**\"")).collect();
        let text = format!(
            "# Configuration of tx0; `tx0 init` writes a file that shows every setting.\n# Code that is not the project's own is not checked.\nexclude = [{}]\n",
            list.join(", ")
        );
        b.change(&project(
            "config",
            crate::check::CONFIG_FILE,
            "exclude vendored code",
            new_file(text, false),
        ));
        items.push(b.finish());
    }
    for client in &found.clients {
        let mut b = new(client.id, client.name, Some(client.name));
        let mut global = false;
        for change in client.changes() {
            if change.scope != Scope::Project && !cover.user_files {
                if !b.done(&change) {
                    b.note(outside_note(&change, probe, cover));
                }
                continue;
            }
            global |= b.change(&change) && change.scope != Scope::Project;
        }
        if global {
            b.note(format!(
                "{} reads only its global configuration, so this applies to every project",
                client.name
            ));
        }
        let mut item = b.finish();
        if item.state == State::Done && !item.notes.is_empty() {
            item.state = State::Blocked;
        }
        items.push(item);
    }
    if !found.clients.is_empty() {
        let mut b = new("agents-md", "How to use tx0, for agents (AGENTS.md)", None);
        b.change(&clients::agents_section());
        items.push(b.finish());
    }
    if cover.agents_only {
        return items;
    }
    items.extend(ci(found, manifest));
    for hooks in &found.hooks {
        items.push(pre_commit(*hooks, found, manifest));
    }
    for editor in &found.editors {
        if let Some(item) = editor_item(*editor, found, manifest, cover) {
            items.push(item);
        }
    }
    items
}

/// The note on a file outside the repository that is written only with `--user`: what
/// would be added where, and the command that adds it.
fn outside_note(change: &Change, probe: &Probe, cover: Cover) -> String {
    let file = change.file(probe).map_or_else(|| change.path.to_owned(), |f| shown(&f));
    let command = if cover.agents_only { "tx0 init --agents --user" } else { "tx0 setup --user" };
    let what = change.what.strip_prefix("the ").unwrap_or(change.what);
    format!(
        "{file} is outside the repository and applies to every project; run `{command}` to add the {what} there"
    )
}

fn project(client: &'static str, path: &'static str, what: &'static str, edit: Edit) -> Change {
    Change { client, scope: Scope::Project, path, what, edit }
}

fn new_file(content: String, executable: bool) -> Edit {
    Edit::NewFile { content, executable }
}

fn ci(found: &Found, manifest: &Manifest) -> Vec<Item> {
    let root = &found.root;
    let mut items = Vec::new();
    let on = |host: Host| found.host == Some(host) || found.ci.contains(&host);
    if on(Host::GitHub) {
        let mut b = Builder::new(
            "github-actions",
            "GitHub Actions workflow with code scanning",
            Some("GitHub Actions"),
            manifest,
            &found.probe,
        );
        let workflows = root.join(".github/workflows");
        let present = fs::read_dir(&workflows).is_ok_and(|entries| {
            entries.flatten().any(|e| {
                fs::read_to_string(e.path()).is_ok_and(|t| t.contains("tx0io/tx0") || t.contains("tx0 check"))
            })
        });
        if !present {
            let workflow = content::github_workflow(&found.default_branch);
            b.change(&project(
                "github-actions",
                ".github/workflows/tx0.yml",
                "workflow",
                new_file(workflow, false),
            ));
        }
        items.push(b.finish());
    }
    if on(Host::GitLab) {
        let mut b = Builder::new("gitlab-ci", "GitLab CI job", Some("GitLab CI"), manifest, &found.probe);
        let edit =
            Edit::Append { text: content::gitlab_job(), marker: content::GITLAB_MARKER, executable: false };
        b.change(&project("gitlab-ci", ".gitlab-ci.yml", "a tx0 job with a cache per branch", edit));
        items.push(b.finish());
    }
    for host in [Host::Bitbucket, Host::Azure] {
        if on(host) {
            let mut b =
                Builder::new("ci-note", format!("{} (by hand)", host.ci()), None, manifest, &found.probe);
            b.block(format!(
                "{} is not set up automatically; run `tx0 check --since <base>` in a job, see docs/setup.md",
                host.ci()
            ));
            items.push(b.finish());
        }
    }
    items
}

fn pre_commit(hooks: Hooks, found: &Found, manifest: &Manifest) -> Item {
    let command = content::PRE_COMMIT_COMMAND;
    let (key, title, path, edit) = match hooks {
        Hooks::PreCommit => {
            ("pre-commit", "pre-commit hook", ".pre-commit-config.yaml", Edit::PreCommitHook { command })
        }
        Hooks::Husky => (
            "husky",
            "husky pre-commit hook",
            ".husky/pre-commit",
            Edit::Append { text: format!("{command}\n"), marker: "tx0 ", executable: true },
        ),
        Hooks::Lefthook => {
            let name = lefthook_file(&found.root).unwrap_or("lefthook.yml");
            ("lefthook", "lefthook pre-commit command", name, Edit::LefthookCommand { command })
        }
    };
    let mut b = Builder::new(key, title, Some(hooks.name()), manifest, &found.probe);
    b.change(&project(key, path, "a hook that runs `tx0 check --changed`", edit));
    b.finish()
}

fn editor_item(editor: Editor, found: &Found, manifest: &Manifest, cover: Cover) -> Option<Item> {
    match editor {
        Editor::Neovim => {
            let mut b = Builder::new(
                "neovim",
                "Neovim language server (0.11 and later)",
                Some("Neovim"),
                manifest,
                &found.probe,
            );
            let change = Change {
                client: "neovim",
                scope: Scope::Config,
                path: "nvim/plugin/tx0.lua",
                what: "the language server `tx0 lsp`",
                edit: new_file(content::NEOVIM.to_owned(), false),
            };
            if cover.user_files {
                b.change(&change);
            } else if !b.done(&change) {
                b.note(outside_note(&change, &found.probe, cover));
            }
            let mut item = b.finish();
            if item.state == State::Done && !item.notes.is_empty() {
                item.state = State::Blocked;
            }
            Some(item)
        }
        Editor::Helix => {
            let mut b = Builder::new("helix", "Helix language server", Some("Helix"), manifest, &found.probe);
            let path = ".helix/languages.toml";
            let configured = read(&found.root.join(path))
                .ok()
                .flatten()
                .map(|t| clients::helix_languages(&t))
                .unwrap_or_default();
            let mut languages = Vec::new();
            for (language, name, servers) in content::HELIX_LANGUAGES {
                if !found.languages.iter().any(|l| l == language) {
                    continue;
                }
                if configured.iter().any(|c| c == name) {
                    b.note(format!("{path} configures {name} already; add \"tx0\" to its language-servers"));
                }
                languages.push((*name, *servers));
            }
            b.change(&project(
                "helix",
                path,
                "the language server `tx0 lsp`",
                Edit::HelixServer { languages },
            ));
            Some(b.finish())
        }
        // Zed runs language servers through extensions, and VS Code through an extension of
        // tx0's own that does not exist yet; both get the tool server as clients.
        Editor::Zed | Editor::VsCode => None,
    }
}
