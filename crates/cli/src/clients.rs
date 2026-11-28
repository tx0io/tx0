//! What tx0 needs in the configuration of each coding agent, as changes to files.
//!
//! Every client is a function from nothing to a list of [`Change`]s: a file, whether it
//! belongs to the project or to the user, and an edit that turns the file's current content
//! into the new one. Nothing here writes: `tx0 init --agents` applies the changes, and other
//! commands can plan, show, apply and undo them the same way, since [`Change::apply`] is a
//! function of the current content.
//!
//! Edits keep what is there: JSON members are added or set, entries are appended to arrays
//! only when no entry runs tx0 already, TOML tables and YAML keys are added only when
//! missing, and a Markdown section between markers replaces an earlier version of itself.
//! A file that cannot be read as what it should be (a JSON file with comments, for
//! example) is not touched; the change says what to add by hand.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use tx0_json::Value;

/// Where a file lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    /// In the repository, relative to its root.
    Project,
    /// In the user's home directory, relative to it.
    User,
}

/// One edit of a JSON document.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum JsonEdit {
    /// Sets the member at `keys` (objects are created on the way) to `value`.
    Set { keys: Vec<&'static str>, value: Value },
    /// Appends `value` to the array at `keys` unless an element of it already mentions
    /// `marker`.
    Append { keys: Vec<&'static str>, value: Value, marker: &'static str },
}

/// How a file changes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Edit {
    Json(Vec<JsonEdit>),
    /// A TOML table, added unless the file has a table with this header.
    TomlTable {
        header: &'static str,
        body: String,
    },
    /// Top-level YAML keys with their values as YAML, each added unless the file has it.
    YamlKeys(Vec<(&'static str, String)>),
    /// A Markdown section between tx0's markers, replacing an earlier one.
    Section(String),
    /// A whole file of tx0's own, such as a rule file of a client.
    File(String),
}

/// A change to one file for one client.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Change {
    pub(crate) client: &'static str,
    pub(crate) scope: Scope,
    /// Relative to the project root or to the home directory, by `scope`.
    pub(crate) path: &'static str,
    /// What the change does, in a few words.
    pub(crate) what: &'static str,
    pub(crate) edit: Edit,
}

const BEGIN: &str = "<!-- tx0:begin -->";
const END: &str = "<!-- tx0:end -->";

impl Change {
    /// The file this change edits, given the project root and the home directory.
    pub(crate) fn file(&self, root: &Path, home: Option<&Path>) -> Option<PathBuf> {
        match self.scope {
            Scope::Project => Some(root.join(self.path)),
            Scope::User => home.map(|home| home.join(self.path)),
        }
    }

    /// The new content of the file, given its current content (`None` if it does not
    /// exist); `Ok(None)` when it needs no change.
    ///
    /// # Errors
    ///
    /// When the current content cannot be edited safely; the message says what to add.
    pub(crate) fn apply(&self, current: Option<&str>) -> Result<Option<String>, String> {
        let next = match &self.edit {
            Edit::Json(edits) => apply_json(current, edits)
                .map_err(|reason| format!("{reason}; add by hand:\n{}", indent(&json_of_edits(edits))))?,
            Edit::TomlTable { header, body } => apply_toml(current, header, body),
            Edit::YamlKeys(keys) => apply_yaml(current, keys),
            Edit::Section(body) => apply_section(current, body),
            Edit::File(content) => content.clone(),
        };
        Ok((Some(next.as_str()) != current).then_some(next))
    }
}

fn indent(text: &str) -> String {
    text.lines().fold(String::new(), |mut out, line| {
        let _ = writeln!(out, "    {line}");
        out
    })
}

fn apply_json(current: Option<&str>, edits: &[JsonEdit]) -> Result<String, String> {
    let mut doc = match current.map(str::trim) {
        None | Some("") => Value::Object(Vec::new()),
        Some(text) => {
            tx0_json::parse(text).map_err(|_| "it is not plain JSON (comments are not read)".to_owned())?
        }
    };
    if !matches!(doc, Value::Object(_)) {
        return Err("it is not a JSON object".into());
    }
    for edit in edits {
        match edit {
            JsonEdit::Set { keys, value } => {
                let (last, parents) = keys.split_last().expect("keys are never empty");
                let object = object_at(&mut doc, parents)?;
                match object.iter_mut().find(|(k, _)| k == last) {
                    Some((_, existing)) => existing.clone_from(value),
                    None => object.push(((*last).to_owned(), value.clone())),
                }
            }
            JsonEdit::Append { keys, value, marker } => {
                let (last, parents) = keys.split_last().expect("keys are never empty");
                let object = object_at(&mut doc, parents)?;
                if !object.iter().any(|(k, _)| k == last) {
                    object.push(((*last).to_owned(), Value::Array(Vec::new())));
                }
                let Some((_, Value::Array(items))) = object.iter_mut().find(|(k, _)| k == last) else {
                    return Err(format!("`{last}` is not a list"));
                };
                if !items.iter().any(|item| mentions(item, marker)) {
                    items.push(value.clone());
                }
            }
        }
    }
    Ok(pretty(&doc))
}

/// Whether a string in `value` is `marker`: hooks are told apart by their whole command,
/// so `tx0 hook` is not taken for `tx0 hook --before`.
fn mentions(value: &Value, marker: &str) -> bool {
    match value {
        Value::String(s) => s == marker,
        Value::Array(items) => items.iter().any(|v| mentions(v, marker)),
        Value::Object(members) => members.iter().any(|(_, v)| mentions(v, marker)),
        _ => false,
    }
}

/// The object at `keys`, made where missing.
fn object_at<'a>(doc: &'a mut Value, keys: &[&str]) -> Result<&'a mut Vec<(String, Value)>, String> {
    let mut current = doc;
    for key in keys {
        let Value::Object(members) = current else { return Err(format!("`{key}` is not inside an object")) };
        if !members.iter().any(|(k, _)| k == key) {
            members.push(((*key).to_owned(), Value::Object(Vec::new())));
        }
        current = &mut members.iter_mut().find(|(k, _)| k == key).expect("added above").1;
    }
    match current {
        Value::Object(members) => Ok(members),
        _ => Err(format!("`{}` is not an object", keys.join("."))),
    }
}

/// What the edits would make of an empty document, to show for adding by hand.
fn json_of_edits(edits: &[JsonEdit]) -> String {
    apply_json(None, edits).unwrap_or_default()
}

/// A JSON document with two spaces of indentation, as editors write configuration.
pub(crate) fn pretty(value: &Value) -> String {
    let mut out = String::new();
    write_pretty(&mut out, value, 0);
    out.push('\n');
    out
}

fn write_pretty(out: &mut String, value: &Value, depth: usize) {
    let pad = |out: &mut String, depth: usize| out.push_str(&"  ".repeat(depth));
    match value {
        Value::Array(items) if !items.is_empty() => {
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                pad(out, depth + 1);
                write_pretty(out, item, depth + 1);
                out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
            }
            pad(out, depth);
            out.push(']');
        }
        Value::Object(members) if !members.is_empty() => {
            out.push_str("{\n");
            for (i, (key, item)) in members.iter().enumerate() {
                pad(out, depth + 1);
                out.push_str(&Value::String(key.clone()).to_json());
                out.push_str(": ");
                write_pretty(out, item, depth + 1);
                out.push_str(if i + 1 < members.len() { ",\n" } else { "\n" });
            }
            pad(out, depth);
            out.push('}');
        }
        other => out.push_str(&other.to_json()),
    }
}

fn apply_toml(current: Option<&str>, header: &str, body: &str) -> String {
    let text = current.unwrap_or("");
    let wanted = format!("[{header}]");
    if text.lines().any(|line| line.trim() == wanted) {
        return text.to_owned();
    }
    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    if !out.trim().is_empty() {
        out.push('\n');
    }
    let _ = write!(out, "{wanted}\n{body}");
    out
}

fn apply_yaml(current: Option<&str>, keys: &[(&str, String)]) -> String {
    let mut out = current.unwrap_or("").to_owned();
    for (key, value) in keys {
        let present =
            out.lines().any(|line| line.strip_prefix(key).is_some_and(|rest| rest.starts_with(':')));
        if present {
            continue;
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        let _ = writeln!(out, "{key}:{value}");
    }
    out
}

fn apply_section(current: Option<&str>, body: &str) -> String {
    let section = format!("{BEGIN}\n{}\n{END}\n", body.trim_end());
    let text = current.unwrap_or("");
    if let (Some(start), Some(end)) = (text.find(BEGIN), text.find(END))
        && start < end
    {
        let after = &text[end + END.len()..];
        let after = after.strip_prefix('\n').unwrap_or(after);
        return format!("{}{section}{after}", &text[..start]);
    }
    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(&section);
    out
}

/// What is known about the machine and the project for detecting clients.
#[derive(Clone, Debug)]
pub(crate) struct Probe {
    pub(crate) root: PathBuf,
    pub(crate) home: Option<PathBuf>,
    /// The directories of `PATH`.
    pub(crate) path: Vec<PathBuf>,
}

impl Probe {
    /// The probe of this process: `HOME` and `PATH`.
    pub(crate) fn of_environment(root: &Path) -> Self {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
        let path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        Self { root: root.to_owned(), home, path }
    }

    fn project(&self, relative: &str) -> bool {
        self.root.join(relative).exists()
    }

    fn user(&self, relative: &str) -> bool {
        self.home.as_ref().is_some_and(|home| home.join(relative).exists())
    }

    fn program(&self, name: &str) -> bool {
        self.path.iter().any(|dir| dir.join(name).is_file() || dir.join(format!("{name}.exe")).is_file())
    }
}

/// A coding agent tx0 can be configured for.
pub(crate) struct Client {
    /// The name `--client` takes.
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    detect: fn(&Probe) -> bool,
    changes: fn() -> Vec<Change>,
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

const CLINE_SETTINGS: &str =
    ".config/Code/User/globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json";
const CLINE_DIR: &str = ".config/Code/User/globalStorage/saoudrizwan.claude-dev";
const CLINE_DIR_MAC: &str = "Library/Application Support/Code/User/globalStorage/saoudrizwan.claude-dev";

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
        name: "GitHub Copilot agent mode in VS Code",
        detect: |p| p.project(".vscode") || p.project(".github/copilot-instructions.md") || p.program("code"),
        changes: copilot,
    },
    Client {
        id: "cline",
        name: "Cline",
        detect: |p| p.project(".clinerules") || p.user(CLINE_DIR) || p.user(CLINE_DIR_MAC),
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
        detect: |p| p.project(".zed") || p.user(".config/zed") || p.program("zed"),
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
        edit: Edit::Section(GUIDE.to_owned()),
    }
}

fn obj(members: Vec<(&str, Value)>) -> Value {
    Value::Object(members.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn text(s: &str) -> Value {
    Value::String(s.to_owned())
}

/// `{"command": "tx0", "args": ["mcp"]}`, the server entry most clients take.
fn server() -> Value {
    obj(vec![("command", text("tx0")), ("args", Value::Array(vec![text("mcp")]))])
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
fn command_hook(matcher: &str, command: &str) -> Value {
    obj(vec![
        ("matcher", text(matcher)),
        ("hooks", Value::Array(vec![obj(vec![("type", text("command")), ("command", text(command))])])),
    ])
}

/// Hooks before and after edits, for clients with Claude Code's hook format.
fn hooks(before: &'static str, after: &'static str, matcher: &str) -> Vec<JsonEdit> {
    vec![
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

fn claude() -> Vec<Change> {
    vec![
        Change {
            client: "claude",
            scope: Scope::Project,
            path: ".claude/settings.json",
            what: "hooks: note files before an edit, report what the edit introduced",
            edit: Edit::Json(hooks("PreToolUse", "PostToolUse", CLAUDE_EDITS)),
        },
        mcp_servers("claude", Scope::Project, ".mcp.json"),
        Change {
            client: "claude",
            scope: Scope::Project,
            path: "CLAUDE.md",
            what: "how to use tx0 findings",
            edit: Edit::Section(GUIDE.to_owned()),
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
    edits.extend(hooks("BeforeTool", "AfterTool", GEMINI_EDITS));
    edits.push(JsonEdit::Set {
        keys: vec!["context", "fileName"],
        value: Value::Array(vec![text("AGENTS.md"), text("GEMINI.md")]),
    });
    vec![Change {
        client: "gemini",
        scope: Scope::Project,
        path: ".gemini/settings.json",
        what: "tool server `tx0 mcp`, hooks around edits, AGENTS.md as context",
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
                value: obj(vec![
                    ("type", text("stdio")),
                    ("command", text("tx0")),
                    ("args", Value::Array(vec![text("mcp")])),
                ]),
            }]),
        },
        Change {
            client: "copilot",
            scope: Scope::Project,
            path: ".github/copilot-instructions.md",
            what: "how to use tx0 findings",
            edit: Edit::Section(GUIDE.to_owned()),
        },
    ]
}

fn cline() -> Vec<Change> {
    vec![mcp_servers("cline", Scope::User, CLINE_SETTINGS), rules_file("cline", ".clinerules/tx0.md", "")]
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
            value: obj(vec![
                ("source", text("custom")),
                ("command", text("tx0")),
                ("args", Value::Array(vec![text("mcp")])),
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
        edit: Edit::YamlKeys(vec![
            ("lint-cmd", "\n  - \"tx0 hook\"".to_owned()),
            ("auto-lint", " true".to_owned()),
            ("read", "\n  - AGENTS.md".to_owned()),
        ]),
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
- Before you finish, run `tx0 check --changed --format agent` (MCP: `check_changed`) to see
  everything your changes introduced.
";

#[cfg(test)]
mod tests {
    use super::{CLIENTS, Change, Edit, Scope, apply_section, apply_toml, apply_yaml, plan};

    #[test]
    fn sections_replace_their_earlier_version() {
        let once = apply_section(Some("# Project\n"), "new text");
        assert_eq!(once, "# Project\n\n<!-- tx0:begin -->\nnew text\n<!-- tx0:end -->\n");
        let twice = apply_section(Some(&once.replace("new text", "old text")), "new text");
        assert_eq!(twice, once);
        assert_eq!(apply_section(Some(&once), "new text"), once);
    }

    #[test]
    fn toml_tables_and_yaml_keys_are_added_once() {
        let first = apply_toml(Some("model = \"o4\"\n"), "mcp_servers.tx0", "command = \"tx0\"\n");
        assert_eq!(first, "model = \"o4\"\n\n[mcp_servers.tx0]\ncommand = \"tx0\"\n");
        assert_eq!(apply_toml(Some(&first), "mcp_servers.tx0", "x = 1\n"), first);
        let yaml = apply_yaml(Some("model: x"), &[("auto-lint", " true".into()), ("model", " y".into())]);
        assert_eq!(yaml, "model: x\nauto-lint: true\n");
    }

    #[test]
    fn json_keeps_what_is_there_and_appends_hooks_once() {
        let change = &super::claude()[0];
        let current =
            "{\"model\": \"opus\", \"hooks\": {\"PostToolUse\": [{\"matcher\": \"Bash\", \"hooks\": []}]}}";
        let next = change.apply(Some(current)).unwrap().unwrap();
        let value = tx0_json::parse(&next).unwrap();
        assert_eq!(value.get("model").and_then(|v| v.as_str()), Some("opus"));
        let post = value.get("hooks").and_then(|h| h.get("PostToolUse")).and_then(|v| v.as_array()).unwrap();
        assert_eq!(post.len(), 2, "{next}");
        let pre = value.get("hooks").and_then(|h| h.get("PreToolUse")).and_then(|v| v.as_array()).unwrap();
        assert_eq!(pre.len(), 1, "{next}");
        assert_eq!(change.apply(Some(&next)).unwrap(), None, "a second run changes nothing");
        let refused = change.apply(Some("{ // comment\n}")).unwrap_err();
        assert!(refused.contains("add by hand") && refused.contains("tx0 hook"), "{refused}");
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
        assert!(all.iter().any(|c| matches!(c.edit, Edit::Section(_)) && c.path == "AGENTS.md"));
    }
}
