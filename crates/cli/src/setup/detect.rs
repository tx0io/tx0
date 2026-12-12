//! What `tx0 setup` finds in a repository and on the machine: languages, the git host and
//! its CI, coding agents, editors and pre-commit tools.
//!
//! Detection only reads: directory listings, a few configuration files and `git` for the
//! tracked files and the remote. Clients and editors are found by their configuration
//! directories and by their programs on `PATH`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::clients::{self, Client, Probe};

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

/// Everything detection found.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    pub(crate) root: PathBuf,
    pub(crate) probe: Probe,
    /// The languages tx0 checks that the tree has, most files first.
    pub(crate) languages: Vec<String>,
    pub(crate) host: Option<Host>,
    /// CI systems with configuration in the repository.
    pub(crate) ci: Vec<Host>,
    pub(crate) clients: Vec<&'static Client>,
    pub(crate) editors: Vec<Editor>,
    pub(crate) hooks: Vec<Hooks>,
    /// Tracked directories of code that is not the project's own.
    pub(crate) vendored: Vec<String>,
    pub(crate) default_branch: String,
}

pub(crate) fn detect(probe: Probe) -> Found {
    let root = probe.root.clone();
    let root = root.as_path();
    let files = files(root);
    let languages = languages(&files, &crate::check::checker());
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
    let clients = clients::detect(&probe);
    let editors = [Editor::Neovim, Editor::Helix, Editor::Zed, Editor::VsCode]
        .into_iter()
        .filter(|e| has_editor(*e, &probe))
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
        probe,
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
pub(crate) fn lefthook_file(root: &Path) -> Option<&'static str> {
    ["lefthook.yml", ".lefthook.yml", "lefthook.yaml", ".lefthook.yaml"]
        .into_iter()
        .find(|name| root.join(name).is_file())
}

fn has_editor(editor: Editor, probe: &Probe) -> bool {
    let dir = match editor {
        Editor::Neovim => probe.config.as_ref().map(|c| c.join("nvim")),
        Editor::Helix => probe.config.as_ref().map(|c| c.join("helix")),
        Editor::Zed => probe.config.as_ref().map(|c| c.join("zed")),
        Editor::VsCode => probe.vscode_user.clone(),
    };
    dir.is_some_and(|d| d.is_dir())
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

/// The languages of the packs that handle `files`, by name, most files first: from the
/// packs themselves, so that every language tx0 checks is found.
fn languages(files: &[String], checker: &tx0_check::Checker) -> Vec<String> {
    let mut by_extension: HashMap<&str, String> = HashMap::new();
    let mut by_name: HashMap<&str, String> = HashMap::new();
    for pack in checker.packs() {
        let name = crate::ui::words::language_name(pack.language.name);
        for e in pack.extensions {
            // Entries that start with an uppercase letter are file names, such as Dockerfile.
            let map = if e.starts_with(char::is_uppercase) { &mut by_name } else { &mut by_extension };
            map.entry(e).or_insert_with(|| name.clone());
        }
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for file in files {
        let base = file.rsplit('/').next().unwrap_or(file);
        let name = by_name.get(base).or_else(|| {
            let (_, ext) = base.rsplit_once('.')?;
            by_extension.get(ext).or_else(|| by_extension.get(ext.to_ascii_lowercase().as_str()))
        });
        if let Some(name) = name {
            *counts.entry(name.as_str()).or_default() += 1;
        }
    }
    let mut counts: Vec<(&str, usize)> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    // Nearly every repository has configuration files; they are named only when there is
    // nothing else.
    let code: Vec<String> =
        counts.iter().filter(|(name, _)| !DATA.contains(name)).map(|(name, _)| (*name).to_owned()).collect();
    if code.is_empty() { counts.into_iter().map(|(name, _)| name.to_owned()).collect() } else { code }
}

/// Languages of data and configuration, as [`languages`] names them.
const DATA: [&str; 3] = ["JSON", "YAML", "XML"];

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
        let checker = crate::check::checker();
        let files =
            ["a.py", "b.py", "c.go", "d.tsx", "e.rs", "f", "g.json", "h.json", "i.json"].map(str::to_owned);
        assert_eq!(languages(&files, &checker), ["Python", "Go", "Rust", "TypeScript"]);
    }

    /// Every language tx0 checks is found, not only those of a list kept by hand.
    #[test]
    fn every_language_tx0_checks_is_found() {
        let checker = crate::check::checker();
        for (file, language) in [
            ("app/src/main/java/Main.kt", "Kotlin"),
            ("build.gradle.kts", "Kotlin"),
            ("src/Program.cs", "C#"),
            ("app/Http/Controller.php", "PHP"),
            ("src/main.rs", "Rust"),
            ("src/a.cpp", "C++"),
            ("src/a.c", "C"),
            ("src/Main.java", "Java"),
            ("main.go", "Go"),
            ("a.py", "Python"),
            ("a.ts", "TypeScript"),
            ("a.js", "JavaScript"),
            ("Dockerfile", "Dockerfile"),
            ("scripts/install.sh", "Shell"),
            ("config.yml", "YAML"),
        ] {
            assert_eq!(languages(&[file.to_owned()], &checker), [language], "{file}");
        }
    }
}
