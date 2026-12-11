//! What tx0 needs in the configuration of coding agents and of the tools around a
//! repository, as changes to files.
//!
//! Every client is a function from nothing to a list of [`Change`]s: a file, where it lives
//! (in the project, the home directory or a configuration directory) and an edit that turns
//! the file's current content into the new one. Nothing here writes. `tx0 setup` plans,
//! shows, applies and undoes the changes, and `tx0 init --agents` is `tx0 setup` for the
//! coding agents only; both work on these changes, since [`Change::apply`] is a function of
//! the current content.
//!
//! Edits keep what is there. JSON entries are inserted as a piece of text, so comments,
//! trailing commas, key order and indentation stay as they were, and an entry that exists
//! is left alone whatever its value. Hook entries are added only when no entry runs the same
//! command. TOML tables and YAML keys are added only when missing, a Markdown section between
//! markers replaces an earlier version of itself, and a block is appended to a file only
//! when the file does not have it. A file that cannot be read as what it should be is not
//! touched; the change says what to add by hand.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::jsonc::{self, Json, Outcome};

/// Where a file lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    /// In the repository, relative to its root.
    Project,
    /// In the user's home directory, relative to it.
    User,
    /// In the user's configuration directory: `XDG_CONFIG_HOME`, else `~/.config`.
    Config,
    /// In VS Code's user directory, which holds the settings of its extensions.
    VsCodeUser,
}

/// One edit of a JSON document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum JsonEdit {
    /// Adds the member at `keys` (objects are created on the way) with `value`, unless the
    /// object has that member already.
    Set { keys: Vec<&'static str>, value: Json },
    /// Adds `value` to the array at `keys` unless an element of it has the string `marker`.
    Append { keys: Vec<&'static str>, value: Json, marker: &'static str },
}

/// How a file changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Edit {
    Json(Vec<JsonEdit>),
    /// A TOML table, added unless the file defines `header`.
    TomlTable {
        header: &'static str,
        body: String,
    },
    /// Top-level YAML keys with their values as YAML, each added unless the file has it.
    /// A file that has `marker` needs nothing; one that sets the first key to something else
    /// is left alone.
    YamlKeys {
        keys: Vec<(&'static str, String)>,
        marker: &'static str,
    },
    /// A Markdown section between tx0's markers, replacing an earlier one. With `unless`, a
    /// file that mentions it outside the section (`AGENTS.md`, say) is left as it is.
    Section {
        body: String,
        unless: Option<&'static str>,
    },
    /// A whole file of tx0's own, such as a rule file of a client.
    File(String),
    /// A file created with this content; one that exists with other content is left alone.
    NewFile {
        content: String,
        executable: bool,
    },
    /// A block appended unless the file contains `marker`; a missing file is created.
    Append {
        text: String,
        marker: &'static str,
        executable: bool,
    },
    /// A local hook running `command`, as the first entry of `repos` in a pre-commit
    /// configuration.
    PreCommitHook {
        command: &'static str,
    },
    /// A command of lefthook's `pre-commit` hook.
    LefthookCommand {
        command: &'static str,
    },
    /// The tx0 language server in Helix's `languages.toml`, added to the languages given
    /// with the servers Helix runs for them by default.
    HelixServer {
        languages: Vec<(&'static str, &'static [&'static str])>,
    },
}

/// A change to one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    /// The client or tool the change is for, such as `claude` or `github-actions`.
    pub(crate) client: &'static str,
    pub(crate) scope: Scope,
    /// Relative to the directory of `scope`.
    pub(crate) path: &'static str,
    /// What the change does, in a few words.
    pub(crate) what: &'static str,
    pub(crate) edit: Edit,
}

/// The result of a change: the new content, and the pieces of text inserted into the
/// content before, which undo can take out again when the file changed since.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Applied {
    pub(crate) text: String,
    pub(crate) inserted: Vec<String>,
    pub(crate) executable: bool,
}

const BEGIN: &str = "<!-- tx0:begin -->";
const END: &str = "<!-- tx0:end -->";

impl Change {
    /// The file this change edits.
    pub(crate) fn file(&self, probe: &Probe) -> Option<PathBuf> {
        let base = match self.scope {
            Scope::Project => Some(&probe.root),
            Scope::User => probe.home.as_ref(),
            Scope::Config => probe.config.as_ref(),
            Scope::VsCodeUser => probe.vscode_user.as_ref(),
        };
        base.map(|base| base.join(self.path))
    }

    /// Whether the file is configuration a client reads, rather than instructions.
    pub(crate) fn is_configuration(&self) -> bool {
        matches!(self.edit, Edit::Json(_) | Edit::TomlTable { .. } | Edit::YamlKeys { .. })
    }

    /// The new content of the file, given its current content (`None` if it does not
    /// exist); `Ok(None)` when it needs no change.
    ///
    /// # Errors
    ///
    /// When the current content cannot be edited safely; the message says why, and what to
    /// add by hand where that helps.
    pub(crate) fn apply(&self, current: Option<&str>) -> Result<Option<String>, String> {
        Ok(self.applied(current)?.map(|a| a.text))
    }

    /// As [`Change::apply`], with the pieces of text inserted.
    ///
    /// # Errors
    ///
    /// As [`Change::apply`].
    pub(crate) fn applied(&self, current: Option<&str>) -> Result<Option<Applied>, String> {
        let old = current.unwrap_or("");
        let mut executable = false;
        let (text, inserted) = match &self.edit {
            Edit::Json(edits) => apply_json(current, edits)
                .map_err(|reason| format!("{reason}; add by hand:\n{}", indent(&json_of_edits(edits))))?,
            Edit::TomlTable { header, body } => apply_toml(old, header, body)?,
            Edit::YamlKeys { keys, marker } => apply_yaml(old, keys, marker)?,
            Edit::Section { body, unless } => match unless {
                Some(other) if !old.contains(BEGIN) && old.contains(other) => (old.to_owned(), Vec::new()),
                _ => apply_section(old, body),
            },
            Edit::File(content) => (content.clone(), Vec::new()),
            Edit::NewFile { content, executable: x } => match current {
                Some(text) if text != content => return Err("it exists with other content".to_owned()),
                _ => {
                    executable = *x;
                    (content.clone(), Vec::new())
                }
            },
            Edit::Append { text, marker, executable: x } => {
                executable = *x && current.is_none();
                if old.contains(marker) { (old.to_owned(), Vec::new()) } else { append_block(old, text) }
            }
            Edit::PreCommitHook { command } => apply_pre_commit(old, command)?,
            Edit::LefthookCommand { command } => apply_lefthook(old, command),
            Edit::HelixServer { languages } => apply_helix(old, languages)?,
        };
        if Some(text.as_str()) == current {
            return Ok(None);
        }
        Ok(Some(Applied { text, inserted, executable }))
    }
}

fn indent(text: &str) -> String {
    text.lines().fold(String::new(), |mut out, line| {
        let _ = writeln!(out, "    {line}");
        out
    })
}

/// `text` appended to `old` as a block of its own, and the piece appended.
fn append_block(old: &str, text: &str) -> (String, Vec<String>) {
    let fragment = match old {
        "" => text.to_owned(),
        t if t.ends_with("\n\n") => text.to_owned(),
        t if t.ends_with('\n') => format!("\n{text}"),
        _ => format!("\n\n{text}"),
    };
    (format!("{old}{fragment}"), vec![fragment])
}

/// `text` inserted at `at` of `old`.
fn insert_at(old: &str, at: usize, text: &str) -> (String, Vec<String>) {
    (format!("{}{text}{}", &old[..at], &old[at..]), vec![text.to_owned()])
}

fn apply_json(current: Option<&str>, edits: &[JsonEdit]) -> Result<(String, Vec<String>), String> {
    let mut text = current.unwrap_or("").to_owned();
    let mut inserted = Vec::new();
    for edit in edits {
        let outcome = match edit {
            JsonEdit::Set { keys, value } => {
                let (last, parents) = keys.split_last().expect("keys are never empty");
                jsonc::ensure(&text, parents, last, value)
            }
            JsonEdit::Append { keys, value, marker } => {
                // Hooks are told apart by their whole command, so `tx0 hook` is not taken
                // for `tx0 hook --before`.
                jsonc::ensure_element(&text, keys, &format!("\"{marker}\""), value)
            }
        };
        match outcome.map_err(|e| format!("it is not valid JSON ({e})"))? {
            Outcome::Present => {}
            Outcome::Inserted(piece) => {
                text = piece.text;
                inserted.push(piece.fragment);
            }
            Outcome::Blocked(why) => return Err(why),
        }
    }
    Ok((text, inserted))
}

/// What the edits would make of an empty document, to show for adding by hand.
fn json_of_edits(edits: &[JsonEdit]) -> String {
    apply_json(None, edits).map(|(text, _)| text).unwrap_or_default()
}

fn apply_toml(old: &str, header: &str, body: &str) -> Result<(String, Vec<String>), String> {
    let doc = tx0_toml::parse(old).map_err(|e| format!("it is not valid TOML ({e})"))?;
    if doc.optional(header).ok().flatten().is_some() {
        return Ok((old.to_owned(), Vec::new()));
    }
    Ok(append_block(old, &format!("[{header}]\n{body}")))
}

fn yaml_has_key(text: &str, key: &str) -> bool {
    text.lines().any(|line| line.strip_prefix(key).is_some_and(|rest| rest.starts_with(':')))
}

fn apply_yaml(old: &str, keys: &[(&str, String)], marker: &str) -> Result<(String, Vec<String>), String> {
    if old.contains(marker) {
        return Ok((old.to_owned(), Vec::new()));
    }
    if let Some((first, _)) = keys.first()
        && yaml_has_key(old, first)
    {
        return Err(format!("it sets `{first}` already; add `{marker}` to it by hand"));
    }
    let mut out = old.to_owned();
    for (key, value) in keys {
        if yaml_has_key(&out, key) {
            continue;
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        let _ = writeln!(out, "{key}:{value}");
    }
    let fragment = out[old.len()..].to_owned();
    Ok((out, vec![fragment]))
}

fn apply_section(old: &str, body: &str) -> (String, Vec<String>) {
    let section = format!("{BEGIN}\n{}\n{END}\n", body.trim_end());
    if let (Some(start), Some(end)) = (old.find(BEGIN), old.find(END))
        && start < end
    {
        let after = &old[end + END.len()..];
        let after = after.strip_prefix('\n').unwrap_or(after);
        return (format!("{}{section}{after}", &old[..start]), Vec::new());
    }
    append_block(old, &section)
}

/// An entry of `repos` in `.pre-commit-config.yaml`, indented by `indent`.
fn pre_commit_repo(indent: &str, command: &str) -> String {
    [
        "- repo: local".to_owned(),
        "  hooks:".to_owned(),
        "    - id: tx0".to_owned(),
        "      name: tx0".to_owned(),
        format!("      entry: {command}"),
        "      language: system".to_owned(),
        "      pass_filenames: false".to_owned(),
    ]
    .iter()
    .fold(String::new(), |mut out, line| {
        let _ = writeln!(out, "{indent}{line}");
        out
    })
}

fn apply_pre_commit(old: &str, command: &str) -> Result<(String, Vec<String>), String> {
    if old.contains("id: tx0") || old.contains(command) {
        return Ok((old.to_owned(), Vec::new()));
    }
    if old.trim().is_empty() {
        return Ok(append_block(old, &format!("repos:\n{}", pre_commit_repo("  ", command))));
    }
    match yaml_block_after(old, "repos:") {
        Some((at, indent)) => {
            let indent = indent.unwrap_or_else(|| "  ".to_owned());
            Ok(insert_at(old, at, &pre_commit_repo(&indent, command)))
        }
        None => Err(format!("it has no `repos:` block to add to; add a local hook that runs `{command}`")),
    }
}

fn apply_lefthook(old: &str, command: &str) -> (String, Vec<String>) {
    if old.contains(command) {
        return (old.to_owned(), Vec::new());
    }
    let Some((after_hook, child)) = yaml_block_after(old, "pre-commit:") else {
        return append_block(old, &format!("pre-commit:\n  commands:\n    tx0:\n      run: {command}\n"));
    };
    let child = child.unwrap_or_else(|| "  ".to_owned());
    // The `commands:` of the `pre-commit:` block, if it has one.
    let block_end = block_end(old, after_hook);
    let commands = old[after_hook..block_end]
        .match_indices(&format!("\n{child}commands:"))
        .next()
        .map(|(i, _)| after_hook + i + 1)
        .or_else(|| old[after_hook..].starts_with(&format!("{child}commands:")).then_some(after_hook));
    if let Some(line) = commands {
        let after = old[line..].find('\n').map_or(old.len(), |i| line + i + 1);
        let inner = next_indent(old, after).filter(|i| i.len() > child.len()).unwrap_or(format!("{child}  "));
        let unit = &inner[child.len()..];
        insert_at(old, after, &format!("{inner}tx0:\n{inner}{unit}run: {command}\n"))
    } else {
        let unit = &child;
        insert_at(
            old,
            after_hook,
            &format!("{child}commands:\n{child}{unit}tx0:\n{child}{unit}{unit}run: {command}\n"),
        )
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

/// The languages `languages.toml` configures, by name; an entry there replaces Helix's
/// own, so tx0 is not added to them.
pub(crate) fn helix_languages(text: &str) -> Vec<String> {
    let Ok(doc) = tx0_toml::parse(text) else { return Vec::new() };
    doc.optional("language")
        .ok()
        .flatten()
        .and_then(|item| item.items().ok())
        .map(|items| items.filter_map(|i| i.get_str("name").ok().map(str::to_owned)).collect())
        .unwrap_or_default()
}

fn apply_helix(
    old: &str,
    languages: &[(&'static str, &'static [&'static str])],
) -> Result<(String, Vec<String>), String> {
    let doc = tx0_toml::parse(old).map_err(|e| format!("it is not valid TOML ({e})"))?;
    if doc.optional("language-server.tx0").ok().flatten().is_some() {
        return Ok((old.to_owned(), Vec::new()));
    }
    let configured = helix_languages(old);
    let mut add = String::from("[language-server.tx0]\ncommand = \"tx0\"\nargs = [\"lsp\"]\n");
    for (name, servers) in languages {
        if configured.iter().any(|c| c == name) {
            continue;
        }
        let list: Vec<String> = servers.iter().chain(&["tx0"]).map(|s| format!("\"{s}\"")).collect();
        let _ = writeln!(add, "\n[[language]]\nname = \"{name}\"\nlanguage-servers = [{}]", list.join(", "));
    }
    Ok(append_block(old, &add))
}

/// What is known about the machine and the project for finding clients and their files.
#[derive(Clone, Debug)]
pub(crate) struct Probe {
    pub(crate) root: PathBuf,
    pub(crate) home: Option<PathBuf>,
    /// `XDG_CONFIG_HOME`, else `~/.config`.
    pub(crate) config: Option<PathBuf>,
    /// VS Code's user directory.
    pub(crate) vscode_user: Option<PathBuf>,
    /// The directories of `PATH`.
    pub(crate) path: Vec<PathBuf>,
}

impl Probe {
    /// The probe of this process: `HOME`, `XDG_CONFIG_HOME` and `PATH`.
    pub(crate) fn of_environment(root: &Path) -> Self {
        Self::of(root, &|name| std::env::var_os(name))
    }

    /// The probe with the environment variables that `var` gives.
    fn of(root: &Path, var: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Self {
        let home = var("HOME").or_else(|| var("USERPROFILE")).map(PathBuf::from);
        let config = var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home.as_ref().map(|h| h.join(".config")));
        let vscode_user = if cfg!(windows) {
            var("APPDATA").map(|d| PathBuf::from(d).join("Code/User"))
        } else if cfg!(target_os = "macos") {
            home.as_ref().map(|h| h.join("Library/Application Support/Code/User"))
        } else {
            config.as_ref().map(|c| c.join("Code/User"))
        };
        let path = var("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        Self { root: root.to_owned(), home, config, vscode_user, path }
    }

    fn project(&self, relative: &str) -> bool {
        self.root.join(relative).exists()
    }

    fn user(&self, relative: &str) -> bool {
        self.home.as_ref().is_some_and(|home| home.join(relative).exists())
    }

    fn config(&self, relative: &str) -> bool {
        self.config.as_ref().is_some_and(|dir| dir.join(relative).exists())
    }

    fn vscode_user(&self, relative: &str) -> bool {
        self.vscode_user.as_ref().is_some_and(|dir| dir.join(relative).exists())
    }

    /// The program `name` on `PATH`.
    pub(crate) fn which(&self, name: &str) -> Option<PathBuf> {
        let names: Vec<String> = if cfg!(windows) {
            vec![format!("{name}.exe"), format!("{name}.cmd"), format!("{name}.bat")]
        } else {
            vec![name.to_owned()]
        };
        self.path
            .iter()
            .filter(|dir| dir.is_absolute())
            .find_map(|dir| names.iter().map(|n| dir.join(n)).find(|candidate| is_program(candidate)))
    }

    fn program(&self, name: &str) -> bool {
        self.which(name).is_some()
    }

    /// Whether a VS Code extension whose directory starts with `prefix` is installed.
    fn extension(&self, prefix: &str) -> bool {
        let Some(home) = &self.home else { return false };
        fs::read_dir(home.join(".vscode/extensions")).is_ok_and(|entries| {
            entries.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with(prefix))
        })
    }
}

fn is_program(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else { return false };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        metadata.is_file()
    }
}

/// A coding agent tx0 can be configured for.
pub(crate) struct Client {
    /// The name `--client` and `--skip` take.
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    detect: fn(&Probe) -> bool,
    changes: fn() -> Vec<Change>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id)
    }
}

impl Client {
    pub(crate) fn detected(&self, probe: &Probe) -> bool {
        (self.detect)(probe)
    }

    pub(crate) fn changes(&self) -> Vec<Change> {
        (self.changes)()
    }
}

/// The tools of Claude Code that edit files.
const CLAUDE_EDITS: &str = "Edit|MultiEdit|Write|NotebookEdit";

/// The tools of Gemini CLI that edit files.
const GEMINI_EDITS: &str = "write_file|replace";

/// The shell tool of Claude Code.
const CLAUDE_SHELL: &str = "Bash";

/// The shell tool of Gemini CLI.
const GEMINI_SHELL: &str = "run_shell_command";

const CLINE_DIR: &str = "globalStorage/saoudrizwan.claude-dev";
const CLINE_SETTINGS: &str = "globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json";

pub(crate) const CLIENTS: &[Client] = &[
    Client {
        id: "claude",
        name: "Claude Code",
        detect: |p| {
            p.project(".claude") || p.project("CLAUDE.md") || p.user(".claude") || p.program("claude")
        },
        changes: claude,
    },
    Client {
        id: "codex",
        name: "Codex CLI",
        detect: |p| p.project(".codex") || p.user(".codex") || p.program("codex"),
        changes: codex,
    },
    Client {
        id: "cursor",
        name: "Cursor",
        detect: |p| p.project(".cursor") || p.user(".cursor") || p.program("cursor"),
        changes: cursor,
    },
    Client {
        id: "gemini",
        name: "Gemini CLI",
        detect: |p| {
            p.project(".gemini") || p.project("GEMINI.md") || p.user(".gemini") || p.program("gemini")
        },
        changes: gemini,
    },
    Client {
        id: "copilot",
        name: "GitHub Copilot in VS Code",
        detect: |p| {
            p.project(".vscode")
                || p.project(".github/copilot-instructions.md")
                || p.user(".vscode")
                || p.vscode_user("")
                || p.program("code")
        },
        changes: copilot,
    },
    Client {
        id: "cline",
        name: "Cline",
        detect: |p| {
            p.project(".clinerules") || p.vscode_user(CLINE_DIR) || p.extension("saoudrizwan.claude-dev-")
        },
        changes: cline,
    },
    Client {
        id: "windsurf",
        name: "Windsurf",
        detect: |p| p.project(".windsurf") || p.user(".codeium/windsurf") || p.program("windsurf"),
        changes: windsurf,
    },
    Client {
        id: "zed",
        name: "Zed",
        detect: |p| p.project(".zed") || p.config("zed") || p.program("zed") || p.program("zeditor"),
        changes: zed,
    },
    Client {
        id: "aider",
        name: "Aider",
        detect: |p| p.project(".aider.conf.yml") || p.user(".aider.conf.yml") || p.program("aider"),
        changes: aider,
    },
];

/// The clients found on this machine or in this project.
pub(crate) fn detect(probe: &Probe) -> Vec<&'static Client> {
    CLIENTS.iter().filter(|c| c.detected(probe)).collect()
}

/// The client with this id.
pub(crate) fn by_id(id: &str) -> Option<&'static Client> {
    CLIENTS.iter().find(|c| c.id == id)
}

/// The changes for `clients`, then the section of AGENTS.md that most clients read.
#[cfg(test)]
pub(crate) fn plan(clients: &[&Client]) -> Vec<Change> {
    let mut changes: Vec<Change> = clients.iter().flat_map(|c| c.changes()).collect();
    changes.push(agents_section());
    changes
}

/// The section of AGENTS.md.
pub(crate) fn agents_section() -> Change {
    Change {
        client: "agents",
        scope: Scope::Project,
        path: "AGENTS.md",
        what: "how to use tx0 findings",
        edit: Edit::Section { body: GUIDE.to_owned(), unless: None },
    }
}

/// `{"command": "tx0", "args": ["mcp"]}`, the server entry most clients take.
fn server() -> Json {
    Json::object(&[("command", Json::str("tx0")), ("args", Json::Array(vec![Json::str("mcp")]))])
}

fn mcp_servers(client: &'static str, scope: Scope, path: &'static str) -> Change {
    Change {
        client,
        scope,
        path,
        what: "tool server `tx0 mcp`",
        edit: Edit::Json(vec![JsonEdit::Set { keys: vec!["mcpServers", "tx0"], value: server() }]),
    }
}

fn rules_file(client: &'static str, path: &'static str, header: &str) -> Change {
    Change {
        client,
        scope: Scope::Project,
        path,
        what: "instructions for the agent",
        edit: Edit::File(format!("{header}{GUIDE}")),
    }
}

/// A command hook entry as Claude Code and Gemini CLI write them.
fn command_hook(matcher: &str, command: &str) -> Json {
    Json::object(&[
        ("matcher", Json::str(matcher)),
        (
            "hooks",
            Json::Array(vec![Json::object(&[
                ("type", Json::str("command")),
                ("command", Json::str(command)),
            ])]),
        ),
    ])
}

/// Hooks before and after edits, and around shell commands (`shell` names the client's
/// shell tool), for clients with Claude Code's hook format. The shell hooks have commands of
/// their own, so that a second setup adds them to a configuration made without them.
fn hooks(before: &'static str, after: &'static str, matcher: &str, shell: &str) -> Vec<JsonEdit> {
    // Entries are inserted at the start of their array: the shell hooks go in first, so that
    // the hooks for edits come before them.
    vec![
        JsonEdit::Append {
            keys: vec!["hooks", before],
            value: command_hook(shell, "tx0 hook --shell --before"),
            marker: "tx0 hook --shell --before",
        },
        JsonEdit::Append {
            keys: vec!["hooks", after],
            value: command_hook(shell, "tx0 hook --shell"),
            marker: "tx0 hook --shell",
        },
        JsonEdit::Append {
            keys: vec!["hooks", before],
            value: command_hook(matcher, "tx0 hook --before"),
            marker: "tx0 hook --before",
        },
        JsonEdit::Append {
            keys: vec!["hooks", after],
            value: command_hook(matcher, "tx0 hook"),
            marker: "tx0 hook",
        },
    ]
}

/// The path of the Claude Code skill.
pub(crate) const SKILL_PATH: &str = ".claude/skills/tx0/SKILL.md";

pub(crate) fn claude() -> Vec<Change> {
    vec![
        mcp_servers("claude", Scope::Project, ".mcp.json"),
        Change {
            client: "claude",
            scope: Scope::Project,
            path: ".claude/settings.json",
            what: "hooks: note files before an edit or a shell command, report what it introduced",
            edit: Edit::Json(hooks("PreToolUse", "PostToolUse", CLAUDE_EDITS, CLAUDE_SHELL)),
        },
        Change {
            client: "claude",
            scope: Scope::Project,
            path: SKILL_PATH,
            what: "a skill that teaches tx0",
            edit: Edit::File(SKILL.to_owned()),
        },
        Change {
            client: "claude",
            scope: Scope::Project,
            path: "CLAUDE.md",
            what: "how to use tx0 findings, unless it points to AGENTS.md",
            edit: Edit::Section { body: GUIDE.to_owned(), unless: Some("AGENTS.md") },
        },
    ]
}

fn codex() -> Vec<Change> {
    vec![Change {
        client: "codex",
        scope: Scope::User,
        path: ".codex/config.toml",
        what: "tool server `tx0 mcp`",
        edit: Edit::TomlTable {
            header: "mcp_servers.tx0",
            body: "command = \"tx0\"\nargs = [\"mcp\"]\n".to_owned(),
        },
    }]
}

fn cursor() -> Vec<Change> {
    vec![
        mcp_servers("cursor", Scope::Project, ".cursor/mcp.json"),
        rules_file(
            "cursor",
            ".cursor/rules/tx0.mdc",
            "---\ndescription: Static analysis with tx0\nalwaysApply: true\n---\n\n",
        ),
    ]
}

fn gemini() -> Vec<Change> {
    let mut edits = vec![JsonEdit::Set { keys: vec!["mcpServers", "tx0"], value: server() }];
    edits.extend(hooks("BeforeTool", "AfterTool", GEMINI_EDITS, GEMINI_SHELL));
    edits.push(JsonEdit::Set {
        keys: vec!["context", "fileName"],
        value: Json::Array(vec![Json::str("AGENTS.md"), Json::str("GEMINI.md")]),
    });
    vec![Change {
        client: "gemini",
        scope: Scope::Project,
        path: ".gemini/settings.json",
        what: "tool server `tx0 mcp`, hooks around edits and shell commands, AGENTS.md as context",
        edit: Edit::Json(edits),
    }]
}

fn copilot() -> Vec<Change> {
    vec![
        Change {
            client: "copilot",
            scope: Scope::Project,
            path: ".vscode/mcp.json",
            what: "tool server `tx0 mcp`",
            edit: Edit::Json(vec![JsonEdit::Set {
                keys: vec!["servers", "tx0"],
                value: Json::object(&[
                    ("type", Json::str("stdio")),
                    ("command", Json::str("tx0")),
                    ("args", Json::Array(vec![Json::str("mcp")])),
                ]),
            }]),
        },
        Change {
            client: "copilot",
            scope: Scope::Project,
            path: ".github/copilot-instructions.md",
            what: "how to use tx0 findings",
            edit: Edit::Section { body: GUIDE.to_owned(), unless: None },
        },
    ]
}

fn cline() -> Vec<Change> {
    vec![
        mcp_servers("cline", Scope::VsCodeUser, CLINE_SETTINGS),
        rules_file("cline", ".clinerules/tx0.md", ""),
    ]
}

fn windsurf() -> Vec<Change> {
    vec![
        mcp_servers("windsurf", Scope::User, ".codeium/windsurf/mcp_config.json"),
        rules_file("windsurf", ".windsurf/rules/tx0.md", "---\ntrigger: always_on\n---\n\n"),
    ]
}

fn zed() -> Vec<Change> {
    vec![Change {
        client: "zed",
        scope: Scope::Project,
        path: ".zed/settings.json",
        what: "tool server `tx0 mcp`",
        edit: Edit::Json(vec![JsonEdit::Set {
            keys: vec!["context_servers", "tx0"],
            value: Json::object(&[
                ("source", Json::str("custom")),
                ("command", Json::str("tx0")),
                ("args", Json::Array(vec![Json::str("mcp")])),
            ]),
        }]),
    }]
}

fn aider() -> Vec<Change> {
    vec![Change {
        client: "aider",
        scope: Scope::Project,
        path: ".aider.conf.yml",
        what: "tx0 as the linter after each edit, AGENTS.md read",
        edit: Edit::YamlKeys {
            keys: vec![
                ("lint-cmd", "\n  - \"tx0 hook\"".to_owned()),
                ("auto-lint", " true".to_owned()),
                ("read", "\n  - AGENTS.md".to_owned()),
            ],
            marker: "tx0 hook",
        },
    }]
}

/// The section for AGENTS.md, CLAUDE.md and the rule files of other clients.
pub(crate) const GUIDE: &str = "## Static analysis with tx0

This repository is checked with tx0. After each edit a hook runs `tx0 hook` and reports the
problems the edit introduced in this session. Problems that were there before are not shown
and are not yours to fix unless you are asked to.

- Each finding has an id (such as `MB6FV575F`), the line, the level, the rule, a one-line
  reason (`why:`) and, where tx0 knows one, the fix as a diff. Fix what is reported before
  you go on.
- Findings under `hints` are less certain and do not block. Fix them when they are right.
- `tx0 fix --finding ID` applies a fix (MCP: `fix`). `tx0 explain ID` says why and shows the
  corrected code (MCP: `explain`).
- If a finding is wrong or intended, run `tx0 suppress ID --reason \"why\"` (MCP: `suppress`).
  Do not write suppression comments by hand.
- Before you finish, run `tx0 check --changed --hints --format agent` (MCP: `check_changed`)
  to see everything your changes introduced, hints included.
";

/// The Claude Code skill, also in the plugin in `packaging/claude-plugin`.
pub(crate) const SKILL: &str = r#"---
name: tx0
description: Static analysis with tx0. Use after editing code, before finishing a task or committing, and when a hook or the user mentions tx0, a finding, or a finding id such as WQ9WMD91C. Covers checking, reading findings, fixing and suppressing them.
---

# tx0

tx0 is a static analyzer. It finds bugs and security problems, explains them and fixes
them where a fix keeps behaviour. Results are cached, so a check after an edit usually takes
milliseconds; run it as often as you like.

## When to run it

- A hook runs `tx0 hook` after each edit and reports the problems the edit introduced in
  this session. Deal with them before going on. Findings under `hints` are less certain and
  do not block.
- Before finishing a task, run `tx0 check --changed --hints --format agent`. It reports what
  your changes introduced, with the same hints as the hook. Leave no new finding without a
  fix or a reason.
- Findings that existed before your change are not yours to fix unless you are asked to.

When the tx0 MCP server is connected, its tools do the same: `check_changed`, `explain`,
`fix`, `suppress`, `rules_for`, and `check_text` for content not saved yet.

## Reading findings

```
tx0: 1 new problem (1 warning) in 1 file
api/order.go
  WQ9WMD91C 14:2 warning tx0/go:self-assignment `total` is assigned to itself
    14 | 	total = total
       | 	^^^^^
    why: an assignment of a value to itself has no effect
    fix (safe): remove the assignment
next: tx0 fix --finding ID | tx0 explain ID | tx0 suppress ID --reason TEXT
```

- Findings are grouped by file. Each starts with its id, then line:column, the level
  (`error`, `warning` or `note`), the rule and the message, a one-line reason and, where
  one is known, the fix as a diff.
- The id is the same on every machine and stays when unrelated code changes or the code
  is moved or reformatted. Commands take the full id or a unique prefix of 4 to 8 symbols;
  case does not matter.
- The same finding in several files has a longer id that includes the file, and that id
  changes when the file is renamed. An id that names several findings is refused with a
  list of them and their files; take the longer id of the one you mean.

## Fixing

- `tx0 fix --finding ID` applies the fix of one finding. A fix marked `unsafe` may change
  behaviour: read its diff, then apply it with `--unsafe` (MCP: `unsafe: true`). Only rules
  of tier `default` have safe fixes.
- `tx0 explain ID` shows the finding, why it matters and the corrected code.
  `tx0 explain RULE` describes a rule, such as `tx0 explain tx0/go:self-assignment`.
- Without a fix, change the code yourself and check again.

## Suppressing

If a finding is wrong, or the code is meant to be that way:

```
tx0 suppress ID --reason "why this is fine"
```

This writes the suppression comment in the syntax of the file and checks that it
suppresses only that finding. Do not write suppression comments by hand, and do not
suppress a finding only to make the check pass; tell the user instead.

## Commands

| Command | Does |
|---|---|
| `tx0 check --changed --hints --format agent` | what the uncommitted changes introduced |
| `tx0 check --since main --format agent` | findings new since a revision |
| `tx0 check PATH --format agent` | all findings in some files or directories |
| `tx0 explain ID` or `tx0 explain RULE` | what a finding or rule means, and the fix |
| `tx0 fix --finding ID` | apply the fix of one finding |
| `tx0 suppress ID --reason TEXT` | suppress one finding, with a reason |
| `tx0 rules --path FILE` | the rules that run on a file |

Exit codes: 0 passed, 1 findings fail the gate, 2 usage or configuration error, 3 tx0
could not run. The optional `tx0.toml` at the root sets the tier, excluded paths, rule
levels and the gate.
"#;

#[cfg(test)]
mod tests {
    use super::{
        CLIENTS, Change, Edit, Scope, apply_lefthook, apply_pre_commit, apply_section, apply_toml,
        apply_yaml, block_end, plan, yaml_block_after,
    };

    fn text(change: &Change, current: Option<&str>) -> String {
        change.apply(current).unwrap().unwrap()
    }

    #[test]
    fn sections_replace_their_earlier_version() {
        let (once, inserted) = apply_section("# Project\n", "new text");
        assert_eq!(once, "# Project\n\n<!-- tx0:begin -->\nnew text\n<!-- tx0:end -->\n");
        assert_eq!(once.replacen(&inserted[0], "", 1), "# Project\n");
        let (twice, _) = apply_section(&once.replace("new text", "old text"), "new text");
        assert_eq!(twice, once);
        assert_eq!(apply_section(&once, "new text").0, once);
        let claude = super::claude().into_iter().find(|c| c.path == "CLAUDE.md").unwrap();
        assert_eq!(claude.apply(Some("Read AGENTS.md first.\n")).unwrap(), None);
        assert!(text(&claude, None).contains("## Static analysis with tx0"));
    }

    #[test]
    fn toml_tables_and_yaml_keys_are_added_once() {
        let (first, _) = apply_toml("model = \"o4\"\n", "mcp_servers.tx0", "command = \"tx0\"\n").unwrap();
        assert_eq!(first, "model = \"o4\"\n\n[mcp_servers.tx0]\ncommand = \"tx0\"\n");
        assert_eq!(apply_toml(&first, "mcp_servers.tx0", "x = 1\n").unwrap().0, first);
        assert!(apply_toml("[a", "mcp_servers.tx0", "").unwrap_err().contains("not valid TOML"));
        let keys = [("auto-lint", " true".to_owned()), ("model", " y".to_owned())];
        let (yaml, inserted) = apply_yaml("model: x", &keys, "tx0").unwrap();
        assert_eq!(yaml, "model: x\nauto-lint: true\n");
        assert_eq!(inserted, ["\nauto-lint: true\n"]);
        let refused = apply_yaml("lint-cmd: flake8\n", &[("lint-cmd", " x".to_owned())], "tx0 hook");
        assert!(refused.unwrap_err().contains("add `tx0 hook` to it by hand"));
    }

    #[test]
    fn json_keeps_what_is_there_and_appends_hooks_once() {
        let change = super::claude().into_iter().find(|c| c.path == ".claude/settings.json").unwrap();
        let current = "{\n  // mine\n  \"model\": \"opus\",\n  \"hooks\": {\"PostToolUse\": [{\"matcher\": \"Bash\", \"hooks\": []}]}\n}\n";
        let applied = change.applied(Some(current)).unwrap().unwrap();
        let next = &applied.text;
        assert!(next.contains("// mine"), "{next}");
        let value = tx0_json::parse(&next.replace("// mine", "")).unwrap();
        assert_eq!(value.get("model").and_then(|v| v.as_str()), Some("opus"));
        let post = value.get("hooks").and_then(|h| h.get("PostToolUse")).and_then(|v| v.as_array()).unwrap();
        assert_eq!(post.len(), 3, "{next}");
        let pre = value.get("hooks").and_then(|h| h.get("PreToolUse")).and_then(|v| v.as_array()).unwrap();
        assert_eq!(pre.len(), 2, "{next}");
        let shell = |entries: &[tx0_json::Value]| {
            entries
                .iter()
                .filter_map(|e| {
                    e.get("hooks")?.as_array()?.first()?.get("command")?.as_str().map(str::to_owned)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(shell(pre), ["tx0 hook --before", "tx0 hook --shell --before"]);
        assert_eq!(shell(post), ["tx0 hook", "tx0 hook --shell"]);
        // A configuration from before the shell hooks gets them on a second setup.
        let old = "{\"hooks\": {\"PreToolUse\": [{\"matcher\": \"Edit\", \"hooks\": [{\"type\": \"command\", \"command\": \"tx0 hook --before\"}]}], \"PostToolUse\": [{\"matcher\": \"Edit\", \"hooks\": [{\"type\": \"command\", \"command\": \"tx0 hook\"}]}]}}\n";
        let upgraded = change.applied(Some(old)).unwrap().unwrap().text;
        assert_eq!(upgraded.matches("tx0 hook --shell").count(), 2, "{upgraded}");
        assert_eq!(upgraded.matches("\"tx0 hook\"").count(), 1, "{upgraded}");
        let mut undone = next.clone();
        for piece in applied.inserted.iter().rev() {
            undone = undone.replacen(piece.as_str(), "", 1);
        }
        assert_eq!(undone, current, "taking the inserted pieces out undoes the change");
        assert_eq!(change.apply(Some(next)).unwrap(), None, "a second run changes nothing");
        let refused = change.apply(Some("{ \"hooks\": ")).unwrap_err();
        assert!(refused.contains("not valid JSON") && refused.contains("add by hand"), "{refused}");
        assert!(refused.contains("tx0 hook --before"), "{refused}");
    }

    #[test]
    fn pre_commit_and_lefthook_get_an_entry_in_their_blocks() {
        let text = "default_stages: [commit]\nrepos:\n  # first\n  - repo: x\nci:\n  a: 1\n";
        let (at, indent) = yaml_block_after(text, "repos:").unwrap();
        assert_eq!(&text[at..at + 9], "  # first");
        assert_eq!(indent.as_deref(), Some("  "));
        assert_eq!(&text[block_end(text, at)..], "ci:\n  a: 1\n");
        assert_eq!(yaml_block_after("repos:\n- repo: x\n", "repos:").unwrap().1.as_deref(), Some(""));
        assert_eq!(yaml_block_after("repos: []\n", "repos:"), None);
        assert_eq!(yaml_block_after("repos: # c\n", "repos:").unwrap().1, None);
        let (with, _) = apply_pre_commit("repos:\n- repo: x\n", "tx0 check --changed").unwrap();
        assert!(with.starts_with("repos:\n- repo: local\n  hooks:\n    - id: tx0\n"), "{with}");
        assert_eq!(apply_pre_commit(&with, "tx0 check --changed").unwrap().0, with);
        assert!(apply_pre_commit("repos: []\n", "tx0 check --changed").is_err());
        let (lefthook, _) = apply_lefthook("pre-commit:\n  commands:\n    lint:\n      run: x\n", "tx0 c");
        assert_eq!(
            lefthook,
            "pre-commit:\n  commands:\n    tx0:\n      run: tx0 c\n    lint:\n      run: x\n"
        );
        let (bare, _) = apply_lefthook("pre-commit:\n  parallel: true\n", "tx0 c");
        assert_eq!(bare, "pre-commit:\n  commands:\n    tx0:\n      run: tx0 c\n  parallel: true\n");
    }

    #[test]
    fn new_files_leave_other_content_alone() {
        let change = Change {
            client: "x",
            scope: Scope::Project,
            path: "x",
            what: "x",
            edit: Edit::NewFile { content: "a\n".into(), executable: true },
        };
        assert!(change.applied(None).unwrap().unwrap().executable);
        assert_eq!(change.apply(Some("a\n")).unwrap(), None);
        assert!(change.apply(Some("b\n")).is_err());
    }

    #[test]
    fn every_client_has_changes_and_no_file_is_changed_twice() {
        for client in CLIENTS {
            let changes = client.changes();
            assert!(!changes.is_empty(), "{}", client.id);
            for change in &changes {
                assert_eq!(change.client, client.id);
                assert!(change.apply(None).unwrap().is_some(), "{} {}", client.id, change.path);
            }
        }
        let all = plan(&CLIENTS.iter().collect::<Vec<_>>());
        let mut paths: Vec<(bool, &str)> =
            all.iter().map(|c: &Change| (c.scope == Scope::User, c.path)).collect();
        paths.sort_unstable();
        let before = paths.len();
        paths.dedup();
        assert_eq!(paths.len(), before, "two changes of one file would undo each other");
        assert!(all.iter().any(|c| matches!(c.edit, Edit::Section { .. }) && c.path == "AGENTS.md"));
    }

    /// A probe of a made-up machine whose `PATH` is the given directories.
    fn probe_with_path(path: Vec<std::path::PathBuf>) -> super::Probe {
        super::Probe {
            root: std::path::PathBuf::from("/nonexistent"),
            home: None,
            config: None,
            vscode_user: None,
            path,
        }
    }

    #[test]
    fn programs_are_found_on_path_as_each_system_names_them() {
        let dir = tx0_testkit::TempDir::new();
        let (first, second) = (dir.path().join("first dir"), dir.path().join("zweiter-ördner"));
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        let program = |dir: &std::path::Path, name: &str| {
            let path = dir.join(name);
            std::fs::write(&path, "#!/bin/sh\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            path
        };
        // Windows runs `name.exe`, `name.cmd` and `name.bat`; elsewhere the name itself.
        let (claude, codex) = if cfg!(windows) {
            (program(&second, "claude.cmd"), program(&first, "codex.exe"))
        } else {
            (program(&second, "claude"), program(&first, "codex"))
        };
        // A directory of the same name is not a program, and relative entries are skipped,
        // since they depend on where tx0 happens to run.
        std::fs::create_dir_all(first.join("claude")).unwrap();
        let probe = probe_with_path(vec!["relative".into(), first.clone(), second.clone()]);
        assert_eq!(probe.which("claude"), Some(claude));
        assert_eq!(probe.which("codex"), Some(codex.clone()));
        assert_eq!(probe.which("gemini"), None);
        assert!(probe.program("codex") && !probe.program("aider"));
        // The first directory on PATH wins.
        let later = if cfg!(windows) { program(&second, "codex.exe") } else { program(&second, "codex") };
        assert_eq!(probe.which("codex"), Some(codex));
        let reversed = probe_with_path(vec![second, first]);
        assert_eq!(reversed.which("codex"), Some(later));
    }

    #[test]
    fn a_file_without_permission_to_run_is_not_a_program_on_unix() {
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("aider");
        std::fs::write(&path, "not a program").unwrap();
        let probe = probe_with_path(vec![dir.path().to_owned()]);
        if cfg!(unix) {
            assert_eq!(probe.which("aider"), None, "no execute bit");
        } else {
            assert_eq!(probe.which("aider"), None, "no .exe, .cmd or .bat");
            std::fs::write(dir.path().join("aider.bat"), "@echo off").unwrap();
            assert_eq!(probe.which("aider"), Some(dir.path().join("aider.bat")));
        }
    }

    #[test]
    fn the_probe_reads_each_system_s_places_from_the_environment() {
        use std::ffi::OsString;
        use std::path::{Path, PathBuf};
        let abs = |p: &str| if cfg!(windows) { PathBuf::from(format!("C:{p}")) } else { PathBuf::from(p) };
        let vars = |pairs: Vec<(&'static str, OsString)>| {
            move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone())
        };
        let path_var = std::env::join_paths([abs("/bin"), abs("/usr/local/bin")]).unwrap();
        let env = vars(vec![
            ("HOME", abs("/home/u").into()),
            ("APPDATA", abs("/appdata").into()),
            ("PATH", path_var),
        ]);
        let probe = super::Probe::of(Path::new("/repo"), &env);
        assert_eq!(probe.home, Some(abs("/home/u")));
        assert_eq!(probe.config, Some(abs("/home/u").join(".config")));
        assert_eq!(probe.path, [abs("/bin"), abs("/usr/local/bin")]);
        let vscode = if cfg!(windows) {
            abs("/appdata").join("Code/User")
        } else if cfg!(target_os = "macos") {
            abs("/home/u").join("Library/Application Support/Code/User")
        } else {
            abs("/home/u").join(".config").join("Code/User")
        };
        assert_eq!(probe.vscode_user, Some(vscode));

        // An absolute XDG_CONFIG_HOME is taken, a relative one is not; USERPROFILE stands in
        // for HOME.
        let env =
            vars(vec![("USERPROFILE", abs("/profile").into()), ("XDG_CONFIG_HOME", abs("/xdg").into())]);
        let probe = super::Probe::of(Path::new("/repo"), &env);
        assert_eq!(probe.home, Some(abs("/profile")));
        assert_eq!(probe.config, Some(abs("/xdg")));
        assert!(probe.path.is_empty());
        let env = vars(vec![("HOME", abs("/home/u").into()), ("XDG_CONFIG_HOME", "relative".into())]);
        assert_eq!(super::Probe::of(Path::new("/repo"), &env).config, Some(abs("/home/u").join(".config")));
        let nothing = super::Probe::of(Path::new("/repo"), &|_| None);
        assert_eq!((nothing.home, nothing.config), (None, None));
        if !cfg!(windows) {
            assert_eq!(nothing.vscode_user, None);
        }
    }
}
