//! Running the built `tx0` binary on a project in a temporary directory.
//!
//! Everything a run writes stays inside the directory: the cache is set with `TX0_CACHE`,
//! and `HOME` and `XDG_CACHE_HOME` point into it as well, so that no fallback can reach the
//! real home directory.

#![allow(dead_code)]

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use tx0_json::Value;
use tx0_testkit::TempDir;

pub(crate) struct Project {
    /// Removes everything when the project is dropped.
    _dir: TempDir,
    base: PathBuf,
}

/// What a run of the binary printed and how it ended.
#[derive(Debug)]
pub(crate) struct Run {
    pub(crate) code: Option<i32>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

impl From<Output> for Run {
    fn from(output: Output) -> Self {
        Self {
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }
}

impl Project {
    pub(crate) fn new() -> Self {
        let dir = TempDir::new();
        for sub in ["repo", "home", "xdg"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        // The binary works on canonical paths, and URIs must name the same ones.
        let base = tx0_sys::path::canonicalize(dir.path()).unwrap();
        Self { _dir: dir, base }
    }

    /// The directory that is checked.
    pub(crate) fn root(&self) -> PathBuf {
        self.base.join("repo")
    }

    pub(crate) fn cache(&self) -> PathBuf {
        self.base.join("cache")
    }

    /// A path inside the temporary directory, outside the checked tree.
    pub(crate) fn outside(&self, rel: &str) -> PathBuf {
        self.base.join(rel)
    }

    pub(crate) fn write(&self, rel: &str, content: impl AsRef<[u8]>) {
        let path = self.root().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    pub(crate) fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.root().join(rel)).unwrap()
    }

    /// A command for the binary, run in the project root with the cache in the temporary
    /// directory.
    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_tx0"));
        command
            .current_dir(self.root())
            .env("TX0_CACHE", self.cache())
            // Hooks start no daemon that would outlive the test.
            .env("CI", "1")
            .env("HOME", self.base.join("home"))
            // Where VS Code keeps its settings on Windows: here, as on Linux.
            .env("APPDATA", self.base.join("home/.config"))
            .env("XDG_CACHE_HOME", self.base.join("xdg"))
            .env_remove("XDG_CONFIG_HOME")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.base.join("home/.gitconfig"))
            .env_remove("CLICOLOR_FORCE");
        command
    }

    pub(crate) fn tx0(&self, args: &[&str]) -> Run {
        self.command().args(args).output().unwrap().into()
    }

    /// Runs the binary with `input` on standard input, which is closed afterwards.
    pub(crate) fn tx0_with_input(&self, args: &[&str], input: &[u8]) -> Run {
        let mut child = self
            .command()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = input.to_vec();
        let writer = std::thread::spawn(move || {
            // The server may stop reading early, for example after `exit`.
            let _ = stdin.write_all(&input);
        });
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        output.into()
    }

    /// Runs git in the project root, isolated from the user's configuration. Returns false
    /// when git is not installed.
    pub(crate) fn git(&self, args: &[&str]) -> bool {
        let output = Command::new("git")
            .args(args)
            .current_dir(self.root())
            .env("HOME", self.base.join("home"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.base.join("home/.gitconfig"))
            .output();
        match output {
            Ok(output) => {
                assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
                true
            }
            Err(_) => false,
        }
    }

    pub(crate) fn uri(&self, rel: &str) -> String {
        file_uri(&self.root().join(rel))
    }
}

/// The `file://` URI of an absolute path, as editors send it: `file:///home/x` on Unix and
/// `file:///C:/Users/x` on Windows, without the `\\?\` of canonical Windows paths.
pub(crate) fn file_uri(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text).replace('\\', "/");
    if text.starts_with('/') { format!("file://{text}") } else { format!("file:///{text}") }
}

/// The settings directory of VS Code under the home directory, where tx0 looks for it on
/// this system.
pub(crate) const VSCODE_USER: &str =
    if cfg!(target_os = "macos") { "Library/Application Support/Code/User" } else { ".config/Code/User" };

/// Whether `git` can be run.
pub(crate) fn have_git() -> bool {
    let found = Command::new("git").arg("--version").output().is_ok_and(|o| o.status.success());
    if !found {
        eprintln!("note: git is not installed; skipping");
    }
    found
}

pub(crate) fn json(text: &str) -> Value {
    tx0_json::parse(text).unwrap_or_else(|e| panic!("not JSON ({e}): {text}"))
}

/// The member at a path of keys and array indices, such as `"runs.0.results"`.
pub(crate) fn at<'a>(value: &'a Value, path: &str) -> &'a Value {
    let mut current = value;
    for key in path.split('.') {
        current = match key.parse::<usize>() {
            Ok(i) => current.as_array().and_then(|a| a.get(i)),
            Err(_) => current.get(key),
        }
        .unwrap_or_else(|| panic!("no `{path}` in {}", value.to_json()));
    }
    current
}

pub(crate) fn str_at<'a>(value: &'a Value, path: &str) -> &'a str {
    at(value, path).as_str().unwrap_or_else(|| panic!("`{path}` is not a string"))
}

pub(crate) fn u64_at(value: &Value, path: &str) -> u64 {
    at(value, path).as_u64().unwrap_or_else(|| panic!("`{path}` is not a number"))
}

pub(crate) fn array_at<'a>(value: &'a Value, path: &str) -> &'a [Value] {
    at(value, path).as_array().unwrap_or_else(|| panic!("`{path}` is not an array"))
}

/// A configuration with every rule but the three that only ask for boilerplate (a license
/// header and a final `else` or `default`), which would add a finding to nearly every
/// example. The tests that need the style rules use it.
#[allow(dead_code)]
pub(crate) const ALL_TIER: &str = "tier = \"all\"\n\n[rules]\n\"tx0/go:missing-license-header\" = \"off\"\n\"tx0/go:switch-without-default\" = \"off\"\n\"tx0/go:else-if-without-else\" = \"off\"\n";
