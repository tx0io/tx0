//! The plan of `tx0 setup`: one item per thing it sets up, each with the files it writes.
//!
//! Every item is computed from the files as they are. An item whose files already say what
//! it would write is done, so a second run plans nothing. Files are only ever extended:
//! JSON and TOML get a new entry, YAML and Markdown a new block, and a file that exists
//! with other content is left alone with a note.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use super::clients;
use super::content;
use super::detect::{Client, Editor, Found, Hooks, Host, lefthook_file};
use super::jsonc::{self, Json, Outcome};
use super::manifest::Manifest;

/// A change of one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    pub(crate) path: PathBuf,
    /// The content before, `None` for a new file.
    pub(crate) before: Option<String>,
    pub(crate) after: String,
    /// The text inserted into an existing file, which undo removes when the file changed
    /// in other places since.
    pub(crate) fragment: Option<String>,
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
    pub(crate) changes: Vec<Change>,
    pub(crate) notes: Vec<String>,
    pub(crate) state: State,
}

/// Collects the changes of one item.
pub(crate) struct Builder<'a> {
    item: Item,
    manifest: &'a Manifest,
}

impl<'a> Builder<'a> {
    pub(crate) fn new(
        key: &'static str,
        title: impl Into<String>,
        target: Option<&str>,
        manifest: &'a Manifest,
    ) -> Self {
        let item = Item {
            key,
            title: title.into(),
            target: target.map(str::to_owned),
            changes: Vec::new(),
            notes: Vec::new(),
            state: State::Done,
        };
        Self { item, manifest }
    }

    pub(crate) fn block(&mut self, note: String) {
        self.item.notes.push(note);
        self.item.state = State::Blocked;
    }

    pub(crate) fn push(&mut self, change: Change) {
        self.item.changes.push(change);
    }

    /// A new file with `content`. An existing file stays as it is, unless setup wrote it
    /// and nobody changed it since, which makes it an update.
    pub(crate) fn create(&mut self, path: &Path, content: &str, executable: bool) {
        match read(path) {
            Err(note) => self.block(note),
            Ok(None) => self.push(Change {
                path: path.to_owned(),
                before: None,
                after: content.to_owned(),
                fragment: None,
                executable,
            }),
            Ok(Some(old)) if old == content => {}
            Ok(Some(old)) if self.manifest.wrote(path, &old) => self.push(Change {
                path: path.to_owned(),
                before: Some(old),
                after: content.to_owned(),
                fragment: None,
                executable,
            }),
            Ok(Some(_)) => self.block(format!("{} exists with other content; left alone", shown(path))),
        }
    }

    /// Text added to a file, created if it is missing, unless `present` says the file has
    /// what it needs.
    pub(crate) fn append(&mut self, path: &Path, text: &str, present: impl Fn(&str) -> bool) {
        match read(path) {
            Err(note) => self.block(note),
            Ok(Some(old)) if present(&old) => {}
            Ok(old) => {
                let old_text = old.clone().unwrap_or_default();
                let fragment = match old_text.as_str() {
                    "" => text.to_owned(),
                    t if t.ends_with("\n\n") => text.to_owned(),
                    t if t.ends_with('\n') => format!("\n{text}"),
                    _ => format!("\n\n{text}"),
                };
                self.push(Change {
                    path: path.to_owned(),
                    after: format!("{old_text}{fragment}"),
                    fragment: old.is_some().then(|| fragment.clone()),
                    before: old,
                    executable: false,
                });
            }
        }
    }

    /// `text` inserted at `at` of the existing content `old`.
    pub(crate) fn insert(&mut self, path: &Path, old: &str, at: usize, text: &str) {
        self.push(Change {
            path: path.to_owned(),
            before: Some(old.to_owned()),
            after: format!("{}{text}{}", &old[..at], &old[at..]),
            fragment: Some(text.to_owned()),
            executable: false,
        });
    }

    /// The key `key` in the object at `path` of a JSON file, with `value` if it is missing.
    pub(crate) fn json(&mut self, file: &Path, path: &[&str], key: &str, value: &Json) {
        self.json_with(file, |text| jsonc::ensure(text, path, key, value));
    }

    pub(crate) fn json_with(&mut self, file: &Path, edit: impl Fn(&str) -> Result<Outcome, String>) {
        let old = match read(file) {
            Ok(old) => old,
            Err(note) => return self.block(note),
        };
        match edit(old.as_deref().unwrap_or("")) {
            Ok(Outcome::Present) => {}
            Ok(Outcome::Inserted(inserted)) => self.push(Change {
                path: file.to_owned(),
                fragment: old.is_some().then_some(inserted.fragment),
                before: old,
                after: inserted.text,
                executable: false,
            }),
            Ok(Outcome::Blocked(why)) => self.block(format!("{}: {why}; left alone", shown(file))),
            Err(error) => self.block(format!("{} is not valid JSON ({error}); left alone", shown(file))),
        }
    }

    pub(crate) fn note(&mut self, note: String) {
        self.item.notes.push(note);
    }

    pub(crate) fn json_element(&mut self, file: &Path, path: &[&str], marker: &str, element: &Json) {
        self.json_with(file, |text| jsonc::ensure_element(text, path, marker, element));
    }

    /// A table in a TOML file, appended if the file does not define `key` yet.
    pub(crate) fn toml_table(&mut self, file: &Path, key: &str, table: &str) {
        match read(file) {
            Err(note) => self.block(note),
            Ok(old) => match tx0_toml::parse(old.as_deref().unwrap_or("")) {
                Err(error) => self.block(format!("{} is not valid TOML ({error}); left alone", shown(file))),
                Ok(doc) if doc.optional(key).ok().flatten().is_some() => {}
                Ok(_) => self.append(file, table, |_| false),
            },
        }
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

/// A path as the output shows it: `~/...` under the home directory.
pub(crate) fn shown(path: &Path) -> String {
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
        && let Ok(rest) = path.strip_prefix(&home)
    {
        return format!("~/{}", rest.display());
    }
    path.display().to_string()
}

/// Every item for what was found, in the order they are shown.
pub(crate) fn plan(found: &Found, manifest: &Manifest) -> Vec<Item> {
    let root = &found.root;
    let mut items = Vec::new();
    if !root.join(crate::check::CONFIG_FILE).exists() && !found.vendored.is_empty() {
        let mut b = Builder::new("config", "tx0.toml that leaves out vendored code", None, manifest);
        let list: Vec<String> = found.vendored.iter().map(|d| format!("\"{d}/**\"")).collect();
        let text = format!(
            "# Configuration of tx0; `tx0 init` writes a file that shows every setting.\n# Code that is not the project's own is not checked.\nexclude = [{}]\n",
            list.join(", ")
        );
        b.create(&root.join(crate::check::CONFIG_FILE), &text, false);
        items.push(b.finish());
    }
    for client in &found.clients {
        items.push(clients::item(*client, found, manifest));
        if *client == Client::ClaudeCode {
            let mut b = Builder::new("skill", "Claude Code skill that teaches tx0", None, manifest);
            b.create(&root.join(".claude/skills/tx0/SKILL.md"), content::SKILL, false);
            items.push(b.finish());
        }
    }
    if !found.clients.is_empty() {
        items.push(instructions(root, found, manifest));
    }
    items.extend(ci(found, manifest));
    for hooks in &found.hooks {
        items.push(pre_commit(*hooks, root, manifest));
    }
    for editor in &found.editors {
        if let Some(item) = editor_item(*editor, found, manifest) {
            items.push(item);
        }
    }
    items
}

/// The section for agents in AGENTS.md, and in CLAUDE.md when that does not point there.
fn instructions(root: &Path, found: &Found, manifest: &Manifest) -> Item {
    let agents = root.join("AGENTS.md");
    let claude = root.join("CLAUDE.md");
    let has_claude = claude.is_file();
    let mut files = Vec::new();
    if agents.is_file() || !has_claude {
        files.push(agents);
    }
    if has_claude {
        let points = fs::read_to_string(&claude).is_ok_and(|t| t.contains("AGENTS.md"));
        if !points || files.is_empty() {
            files.push(claude);
        }
    }
    let names: Vec<String> =
        files.iter().filter_map(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
    let mut b = Builder::new(
        "agents-md",
        format!("How to use tx0, for agents ({})", names.join(", ")),
        None,
        manifest,
    );
    let present = |text: &str| text.contains(content::SECTION_START) || text.contains("tx0 check");
    for file in &files {
        b.append(file, content::SECTION, present);
    }
    let _ = found;
    b.finish()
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
        );
        let workflows = root.join(".github/workflows");
        let present = fs::read_dir(&workflows).is_ok_and(|entries| {
            entries.flatten().any(|e| {
                fs::read_to_string(e.path()).is_ok_and(|t| t.contains("tx0io/tx0") || t.contains("tx0 check"))
            })
        });
        if !present {
            b.create(&workflows.join("tx0.yml"), &content::github_workflow(&found.default_branch), false);
        }
        items.push(b.finish());
    }
    if on(Host::GitLab) {
        let mut b = Builder::new("gitlab-ci", "GitLab CI job", Some("GitLab CI"), manifest);
        b.append(&root.join(".gitlab-ci.yml"), &content::gitlab_job(), |t| {
            t.contains(content::GITLAB_MARKER)
        });
        items.push(b.finish());
    }
    for host in [Host::Bitbucket, Host::Azure] {
        if on(host) {
            let mut b = Builder::new("ci-note", format!("{} (by hand)", host.ci()), None, manifest);
            b.block(format!(
                "{} is not set up automatically; run `tx0 check --since <base>` in a job, see docs/setup.md",
                host.ci()
            ));
            items.push(b.finish());
        }
    }
    items
}

fn pre_commit(hooks: Hooks, root: &Path, manifest: &Manifest) -> Item {
    let command = content::PRE_COMMIT_COMMAND;
    match hooks {
        Hooks::PreCommit => {
            let mut b = Builder::new("pre-commit", "pre-commit hook", Some("pre-commit"), manifest);
            let path = root.join(".pre-commit-config.yaml");
            match read(&path) {
                Err(note) => b.block(note),
                Ok(None) => {}
                Ok(Some(text)) if text.contains("id: tx0") || text.contains(command) => {}
                Ok(Some(text)) => match yaml_block_after(&text, "repos:") {
                    Some((at, indent)) => {
                        let indent = indent.unwrap_or_else(|| "  ".to_owned());
                        b.insert(&path, &text, at, &content::pre_commit_repo(&indent));
                    }
                    None => b.block(format!(
                        "{} has no `repos:` block to add to; add a local hook that runs `{command}`",
                        shown(&path)
                    )),
                },
            }
            b.finish()
        }
        Hooks::Husky => {
            let mut b = Builder::new("husky", "husky pre-commit hook", Some("husky"), manifest);
            let path = root.join(".husky/pre-commit");
            if path.exists() {
                b.append(&path, &format!("{command}\n"), |t| t.contains("tx0 "));
            } else {
                b.create(&path, &format!("{command}\n"), true);
            }
            b.finish()
        }
        Hooks::Lefthook => {
            let mut b = Builder::new("lefthook", "lefthook pre-commit command", Some("lefthook"), manifest);
            let Some(path) = lefthook_file(root) else { return b.finish() };
            match read(&path) {
                Err(note) => b.block(note),
                Ok(None) => {}
                Ok(Some(text)) if text.contains(command) => {}
                Ok(Some(text)) => lefthook(&mut b, &path, &text, command),
            }
            b.finish()
        }
    }
}

fn lefthook(b: &mut Builder<'_>, path: &Path, text: &str, command: &str) {
    let Some((after_hook, child)) = yaml_block_after(text, "pre-commit:") else {
        b.append(path, &format!("pre-commit:\n  commands:\n    tx0:\n      run: {command}\n"), |_| false);
        return;
    };
    let child = child.unwrap_or_else(|| "  ".to_owned());
    // The `commands:` of the `pre-commit:` block, if it has one.
    let block_end = block_end(text, after_hook);
    let commands = text[after_hook..block_end]
        .match_indices(&format!("\n{child}commands:"))
        .next()
        .map(|(i, _)| after_hook + i + 1)
        .or_else(|| text[after_hook..].starts_with(&format!("{child}commands:")).then_some(after_hook));
    if let Some(line) = commands {
        let after = text[line..].find('\n').map_or(text.len(), |i| line + i + 1);
        let inner =
            next_indent(text, after).filter(|i| i.len() > child.len()).unwrap_or(format!("{child}  "));
        let unit = &inner[child.len()..];
        b.insert(path, text, after, &format!("{inner}tx0:\n{inner}{unit}run: {command}\n"));
    } else {
        let unit = &child;
        b.insert(
            path,
            text,
            after_hook,
            &format!("{child}commands:\n{child}{unit}tx0:\n{child}{unit}{unit}run: {command}\n"),
        );
    }
}

/// Where the lines after a top-level `key` line start, and the indentation of the first of
/// them, if any is indented (YAML allows a sequence at the same column as its key).
fn yaml_block_after(text: &str, key: &str) -> Option<(usize, Option<String>)> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let content = line.split(" #").next().unwrap_or(line).trim_end();
        if content == key {
            let at = offset + line.len();
            return Some((at, next_indent(text, at).or_else(|| item_at_column_zero(text, at))));
        }
        offset += line.len();
    }
    None
}

/// The indentation of the next line with content at or after `at`, if it is indented.
fn next_indent(text: &str, at: usize) -> Option<String> {
    for line in text[at..].lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = &line[..line.len() - trimmed.len()];
        return (!indent.is_empty()).then(|| indent.to_owned());
    }
    None
}

/// An empty indentation when the next line with content is a sequence item at column zero.
fn item_at_column_zero(text: &str, at: usize) -> Option<String> {
    text[at..]
        .lines()
        .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .filter(|l| l.starts_with("- "))
        .map(|_| String::new())
}

/// Where the block that starts at `at` ends: at the next line with content at column zero.
fn block_end(text: &str, at: usize) -> usize {
    let mut offset = at;
    for line in text[at..].split_inclusive('\n') {
        let first = line.chars().next();
        if first.is_some_and(|c| !c.is_whitespace() && c != '#' && c != '-') {
            return offset;
        }
        offset += line.len();
    }
    text.len()
}

fn editor_item(editor: Editor, found: &Found, manifest: &Manifest) -> Option<Item> {
    match editor {
        Editor::Neovim => {
            let mut b =
                Builder::new("neovim", "Neovim language server (0.11 and later)", Some("Neovim"), manifest);
            let path = found.places.config_join("nvim/plugin/tx0.lua")?;
            b.create(&path, content::NEOVIM, false);
            Some(b.finish())
        }
        Editor::Helix => {
            let mut b = Builder::new("helix", "Helix language server", Some("Helix"), manifest);
            let path = found.root.join(".helix/languages.toml");
            helix(&mut b, &path, found);
            Some(b.finish())
        }
        // Zed runs language servers through extensions, and VS Code through an extension of
        // tx0's own that does not exist yet; both get the tool server as clients.
        Editor::Zed | Editor::VsCode => None,
    }
}

fn helix(b: &mut Builder<'_>, path: &Path, found: &Found) {
    let old = match read(path) {
        Ok(old) => old,
        Err(note) => return b.block(note),
    };
    let text = old.clone().unwrap_or_default();
    let doc = match tx0_toml::parse(&text) {
        Ok(doc) => doc,
        Err(error) => return b.block(format!("{} is not valid TOML ({error}); left alone", shown(path))),
    };
    if doc.optional("language-server.tx0").ok().flatten().is_some() {
        return;
    }
    let configured: Vec<String> = doc
        .optional("language")
        .ok()
        .flatten()
        .and_then(|item| item.items().ok())
        .map(|items| items.filter_map(|i| i.get_str("name").ok().map(str::to_owned)).collect())
        .unwrap_or_default();
    let mut add = String::from("[language-server.tx0]\ncommand = \"tx0\"\nargs = [\"lsp\"]\n");
    for (language, name, servers) in content::HELIX_LANGUAGES {
        if !found.languages.contains(language) {
            continue;
        }
        if configured.iter().any(|c| c == name) {
            b.note(format!("{} configures {name} already; add \"tx0\" to its language-servers", shown(path)));
            continue;
        }
        let list: Vec<String> = servers.iter().chain(&["tx0"]).map(|s| format!("\"{s}\"")).collect();
        let _ = writeln!(add, "\n[[language]]\nname = \"{name}\"\nlanguage-servers = [{}]", list.join(", "));
    }
    b.append(path, &add, |_| false);
}

#[cfg(test)]
mod tests {
    use super::{block_end, yaml_block_after};

    #[test]
    fn yaml_blocks_are_found_with_their_indentation() {
        let text = "default_stages: [commit]\nrepos:\n  # first\n  - repo: x\nci:\n  a: 1\n";
        let (at, indent) = yaml_block_after(text, "repos:").unwrap();
        assert_eq!(&text[at..at + 9], "  # first");
        assert_eq!(indent.as_deref(), Some("  "));
        assert_eq!(&text[block_end(text, at)..], "ci:\n  a: 1\n");
        let flush = "repos:\n- repo: x\n";
        assert_eq!(yaml_block_after(flush, "repos:").unwrap().1.as_deref(), Some(""));
        assert_eq!(yaml_block_after("repos: []\n", "repos:"), None);
        assert_eq!(yaml_block_after("repos: # c\n", "repos:").unwrap().1, None);
    }
}
