//! What `tx0 setup` finds in a repository and on the machine: languages, the git host and
//! its CI, coding agents, editors and pre-commit tools.
//!
//! Detection only reads: directory listings, a few configuration files and `git` for the
//! tracked files and the remote. Clients and editors are found by their configuration
//! directories and by their programs on `PATH`.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The languages tx0 checks, by file name extension.
const LANGUAGES: &[(&str, &[&str])] = &[
    ("C", &["c", "h"]),
    ("Go", &["go"]),
    ("Java", &["java"]),
    ("JavaScript", &["js", "mjs", "cjs", "jsx"]),
    ("Python", &["py", "pyi"]),
    ("TypeScript", &["ts", "mts", "cts", "tsx"]),
];

/// Directories of code that is not the project's own, which a minimal tx0.toml excludes when
/// they are tracked.
const VENDORED: &[&str] = &["vendor", "third_party", "third-party", "external"];

/// The most files looked at to find the languages.
const MAX_FILES: usize = 200_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Host {
    GitHub,
    GitLab,
    Bitbucket,
    Azure,
}

impl Host {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub",
            Self::GitLab => "GitLab",
            Self::Bitbucket => "Bitbucket",
            Self::Azure => "Azure DevOps",
        }
    }

    pub(crate) fn ci(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub Actions",
            Self::GitLab => "GitLab CI",
            Self::Bitbucket => "Bitbucket Pipelines",
            Self::Azure => "Azure Pipelines",
        }
    }
}

/// Coding agents that tx0 can be set up for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Client {
    ClaudeCode,
    Codex,
    Cursor,
    Gemini,
    VsCode,
    Cline,
    Windsurf,
    Zed,
    Aider,
}

impl Client {
    pub(crate) const ALL: [Self; 9] = [
        Self::ClaudeCode,
        Self::Codex,
        Self::Cursor,
        Self::Gemini,
        Self::VsCode,
        Self::Cline,
        Self::Windsurf,
        Self::Zed,
        Self::Aider,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex CLI",
            Self::Cursor => "Cursor",
            Self::Gemini => "Gemini CLI",
            Self::VsCode => "VS Code (Copilot)",
            Self::Cline => "Cline",
            Self::Windsurf => "Windsurf",
            Self::Zed => "Zed",
            Self::Aider => "Aider",
        }
    }

    /// The key of the client's item in the plan, as `--skip` takes it.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
            Self::Cursor => "cursor",
            Self::Gemini => "gemini",
            Self::VsCode => "vscode",
            Self::Cline => "cline",
            Self::Windsurf => "windsurf",
            Self::Zed => "zed",
            Self::Aider => "aider",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Editor {
    Neovim,
    Helix,
    Zed,
    VsCode,
}

impl Editor {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Neovim => "Neovim",
            Self::Helix => "Helix",
            Self::Zed => "Zed",
            Self::VsCode => "VS Code",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hooks {
    PreCommit,
    Husky,
    Lefthook,
}

impl Hooks {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::PreCommit => "pre-commit",
            Self::Husky => "husky",
            Self::Lefthook => "lefthook",
        }
    }
}

/// Where a user's configuration lives.
#[derive(Clone, Debug)]
pub(crate) struct Places {
    pub(crate) home: Option<PathBuf>,
    /// `XDG_CONFIG_HOME`, else `~/.config`.
    pub(crate) config: Option<PathBuf>,
    /// VS Code's user directory, which holds the settings of its extensions.
    pub(crate) vscode_user: Option<PathBuf>,
    path: Option<OsString>,
}

impl Places {
    pub(crate) fn from_env() -> Self {
        let home = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")).map(PathBuf::from);
        let config = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home.as_ref().map(|h| h.join(".config")));
        let vscode_user = if cfg!(windows) {
            env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Code/User"))
        } else if cfg!(target_os = "macos") {
            home.as_ref().map(|h| h.join("Library/Application Support/Code/User"))
        } else {
            config.as_ref().map(|c| c.join("Code/User"))
        };
        Self { home, config, vscode_user, path: env::var_os("PATH") }
    }

    pub(crate) fn home_join(&self, rel: &str) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join(rel))
    }

    pub(crate) fn config_join(&self, rel: &str) -> Option<PathBuf> {
        self.config.as_ref().map(|c| c.join(rel))
    }

    /// The program `name` on `PATH`.
    pub(crate) fn which(&self, name: &str) -> Option<PathBuf> {
        let path = self.path.as_ref()?;
        let names: Vec<String> = if cfg!(windows) {
            vec![format!("{name}.exe"), format!("{name}.cmd"), format!("{name}.bat")]
        } else {
            vec![name.to_owned()]
        };
        env::split_paths(path)
            .filter(|dir| dir.is_absolute())
            .find_map(|dir| names.iter().map(|n| dir.join(n)).find(|candidate| is_program(candidate)))
    }

    fn any_dir(candidates: &[Option<PathBuf>]) -> bool {
        candidates.iter().flatten().any(|p| p.is_dir())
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

/// Everything detection found.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    pub(crate) root: PathBuf,
    pub(crate) places: Places,
    /// The languages tx0 checks that the tree has, most files first.
    pub(crate) languages: Vec<&'static str>,
    pub(crate) host: Option<Host>,
    /// CI systems with configuration in the repository.
    pub(crate) ci: Vec<Host>,
    pub(crate) clients: Vec<Client>,
    pub(crate) editors: Vec<Editor>,
    pub(crate) hooks: Vec<Hooks>,
    /// Tracked directories of code that is not the project's own.
    pub(crate) vendored: Vec<String>,
    pub(crate) default_branch: String,
}

pub(crate) fn detect(root: &Path, places: Places) -> Found {
    let files = files(root);
    let languages = languages(&files);
    let vendored = VENDORED
        .iter()
        .filter(|dir| root.join(dir).is_dir() && files.iter().any(|f| f.starts_with(&format!("{dir}/"))))
        .map(|dir| (*dir).to_owned())
        .collect();
    let host = git(root, &["remote", "get-url", "origin"]).and_then(|url| host_of(&url)).or_else(|| {
        git(root, &["remote"])?
            .lines()
            .find_map(|name| git(root, &["remote", "get-url", name]).and_then(|url| host_of(&url)))
    });
    let mut ci = Vec::new();
    if root.join(".github/workflows").is_dir() {
        ci.push(Host::GitHub);
    }
    if root.join(".gitlab-ci.yml").is_file() {
        ci.push(Host::GitLab);
    }
    if root.join("bitbucket-pipelines.yml").is_file() {
        ci.push(Host::Bitbucket);
    }
    if root.join("azure-pipelines.yml").is_file() || root.join(".azure-pipelines").is_dir() {
        ci.push(Host::Azure);
    }
    let clients = Client::ALL.into_iter().filter(|c| has_client(*c, root, &places)).collect();
    let editors = [Editor::Neovim, Editor::Helix, Editor::Zed, Editor::VsCode]
        .into_iter()
        .filter(|e| has_editor(*e, &places))
        .collect();
    let mut hooks = Vec::new();
    if root.join(".pre-commit-config.yaml").is_file() {
        hooks.push(Hooks::PreCommit);
    }
    if root.join(".husky").is_dir() {
        hooks.push(Hooks::Husky);
    }
    if lefthook_file(root).is_some() {
        hooks.push(Hooks::Lefthook);
    }
    let default_branch = git(root, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .and_then(|r| r.trim().strip_prefix("origin/").map(str::to_owned))
        .or_else(|| git(root, &["symbolic-ref", "--short", "HEAD"]).map(|b| b.trim().to_owned()))
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| "main".to_owned());
    Found {
        root: root.to_owned(),
        places,
        languages,
        host,
        ci,
        clients,
        editors,
        hooks,
        vendored,
        default_branch,
    }
}

/// The configuration file of lefthook, if the repository has one.
pub(crate) fn lefthook_file(root: &Path) -> Option<PathBuf> {
    ["lefthook.yml", ".lefthook.yml", "lefthook.yaml", ".lefthook.yaml"]
        .iter()
        .map(|name| root.join(name))
        .find(|p| p.is_file())
}

fn has_client(client: Client, root: &Path, places: &Places) -> bool {
    let program = |names: &[&str]| names.iter().any(|n| places.which(n).is_some());
    match client {
        Client::ClaudeCode => {
            Places::any_dir(&[places.home_join(".claude"), Some(root.join(".claude"))])
                || program(&["claude"])
        }
        Client::Codex => Places::any_dir(&[places.home_join(".codex")]) || program(&["codex"]),
        Client::Cursor => {
            Places::any_dir(&[places.home_join(".cursor"), Some(root.join(".cursor"))])
                || program(&["cursor"])
        }
        Client::Gemini => {
            Places::any_dir(&[places.home_join(".gemini"), Some(root.join(".gemini"))])
                || program(&["gemini"])
        }
        Client::VsCode => {
            Places::any_dir(&[places.home_join(".vscode"), places.vscode_user.clone()]) || program(&["code"])
        }
        Client::Cline => {
            Places::any_dir(&[places
                .vscode_user
                .as_ref()
                .map(|u| u.join("globalStorage/saoudrizwan.claude-dev"))])
                || has_extension(places, "saoudrizwan.claude-dev-")
        }
        Client::Windsurf => {
            Places::any_dir(&[places.home_join(".codeium/windsurf")]) || program(&["windsurf"])
        }
        Client::Zed => Places::any_dir(&[places.config_join("zed")]) || program(&["zed", "zeditor"]),
        Client::Aider => {
            program(&["aider"])
                || root.join(".aider.conf.yml").is_file()
                || places.home_join(".aider.conf.yml").is_some_and(|p| p.is_file())
        }
    }
}

/// Whether a VS Code extension whose directory starts with `prefix` is installed.
fn has_extension(places: &Places, prefix: &str) -> bool {
    let Some(dir) = places.home_join(".vscode/extensions") else { return false };
    fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with(prefix))
    })
}

fn has_editor(editor: Editor, places: &Places) -> bool {
    match editor {
        Editor::Neovim => Places::any_dir(&[places.config_join("nvim")]),
        Editor::Helix => Places::any_dir(&[places.config_join("helix")]),
        Editor::Zed => Places::any_dir(&[places.config_join("zed")]),
        Editor::VsCode => Places::any_dir(std::slice::from_ref(&places.vscode_user)),
    }
}

/// The output of `git` in `root`, or `None` when it fails or git is missing.
pub(crate) fn git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).current_dir(root).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The files of the tree, relative and separated by `/`: those git tracks, else what a walk
/// finds outside hidden and dependency directories.
fn files(root: &Path) -> Vec<String> {
    if root.join(".git").exists()
        && let Some(listing) = git(root, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
    {
        return listing.split('\0').filter(|f| !f.is_empty()).take(MAX_FILES).map(str::to_owned).collect();
    }
    let mut found = Vec::new();
    let mut stack = vec![(root.to_owned(), String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || matches!(name.as_str(), "node_modules" | "target" | "__pycache__") {
                continue;
            }
            let rel = format!("{prefix}{name}");
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push((entry.path(), format!("{rel}/"))),
                Ok(t) if t.is_file() => found.push(rel),
                _ => {}
            }
            if found.len() >= MAX_FILES {
                return found;
            }
        }
    }
    found
}

fn languages(files: &[String]) -> Vec<&'static str> {
    let mut counts: Vec<(&'static str, usize)> = LANGUAGES.iter().map(|(name, _)| (*name, 0)).collect();
    for file in files {
        let Some((_, ext)) = file.rsplit_once('.') else { continue };
        if let Some(i) = LANGUAGES.iter().position(|(_, exts)| exts.contains(&ext)) {
            counts[i].1 += 1;
        }
    }
    counts.retain(|(_, n)| *n > 0);
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    counts.into_iter().map(|(name, _)| name).collect()
}

/// The host of a remote URL, in the https and the ssh form.
pub(crate) fn host_of(url: &str) -> Option<Host> {
    let url = url.trim().to_lowercase();
    let rest = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
    let host = rest.split(['/', ':']).next().unwrap_or("");
    if host == "github.com" || host.ends_with(".github.com") || host.starts_with("github.") {
        Some(Host::GitHub)
    } else if host.contains("gitlab") {
        Some(Host::GitLab)
    } else if host == "bitbucket.org" || host.contains("bitbucket") {
        Some(Host::Bitbucket)
    } else if host == "dev.azure.com" || host.ends_with(".visualstudio.com") || host.contains("azure") {
        Some(Host::Azure)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{Host, host_of, languages};

    #[test]
    fn hosts_are_read_from_remote_urls() {
        assert_eq!(host_of("git@github.com:tx0io/tx0.git"), Some(Host::GitHub));
        assert_eq!(host_of("https://github.com/tx0io/tx0"), Some(Host::GitHub));
        assert_eq!(host_of("ssh://git@gitlab.example.com:2222/a/b.git"), Some(Host::GitLab));
        assert_eq!(host_of("https://user@bitbucket.org/a/b.git"), Some(Host::Bitbucket));
        assert_eq!(host_of("https://org@dev.azure.com/org/p/_git/r"), Some(Host::Azure));
        assert_eq!(host_of("git@ssh.dev.azure.com:v3/org/p/r"), Some(Host::Azure));
        assert_eq!(host_of("/srv/git/repo.git"), None);
    }

    #[test]
    fn languages_are_ordered_by_files() {
        let files = ["a.py", "b.py", "c.go", "d.tsx", "e.rs", "f"].map(str::to_owned);
        assert_eq!(languages(&files), ["Python", "Go", "TypeScript"]);
    }
}
