//! The oldest Python a file has to run on, from the project's metadata: `requires-python`
//! in `pyproject.toml` (or Poetry's `python` dependency), `python_requires` in `setup.cfg`
//! or `setup.py`, and else the target version of a formatter or type checker configured in
//! `pyproject.toml`.
//!
//! Rules that suggest syntax or a module of a later Python ask for the version through
//! [`PYTHON_PROJECT`], which the checker reads and keys into the cache. A project file
//! without a version passes the question on to the next one, beside it or above it. Where
//! no version is known, the project may support any old Python, so these rules stay silent.

use tx0_rule::{Context, ProjectFile};

/// The project file of the rules that depend on the language version.
pub(crate) const PYTHON_PROJECT: ProjectFile =
    ProjectFile { names: &["pyproject.toml", "setup.cfg", "setup.py"], fact: minimum, inherit: true };

/// The oldest Python a project file allows, such as `3.9`, or an empty string if it says
/// nothing about it.
fn minimum(content: &str) -> String {
    pyproject(content)
        .or_else(|| python_requires(content))
        .map(|(major, minor)| format!("{major}.{minor}"))
        .unwrap_or_default()
}

/// The value of `python_requires` in a `setup.cfg` (`python_requires = >=3.8`) or a
/// `setup.py` (`python_requires=">=3.8"`).
fn python_requires(content: &str) -> Option<(u32, u32)> {
    content.match_indices("python_requires").find_map(|(at, key)| {
        let rest = content[at + key.len()..].trim_start_matches([' ', '\t']);
        let rest = rest.strip_prefix(['=', ':'])?.trim_start_matches([' ', '\t']);
        let value = match rest.chars().next()? {
            quote @ ('"' | '\'') => rest[1..].split(quote).next()?,
            _ => rest.lines().next()?,
        };
        lower_bound(value)
    })
}

/// The version of a `pyproject.toml`: `requires-python` of `[project]`, else the `python`
/// dependency of Poetry, else the oldest target version of Ruff, Black or mypy.
fn pyproject(content: &str) -> Option<(u32, u32)> {
    let mut section = "";
    let (mut requires, mut poetry, mut target) = (None, None, None);
    for line in content.lines() {
        let line = line.split(" #").next().unwrap_or_default().trim();
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']', ' ']);
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim().trim_matches(['"', '\'']), value.trim());
        match (section, key) {
            ("project", "requires-python") => requires = requires.or_else(|| lower_bound(unquote(value))),
            ("tool.poetry.dependencies", "python") => poetry = poetry.or_else(|| lower_bound(unquote(value))),
            ("tool.ruff" | "tool.black", "target-version") | ("tool.mypy", "python_version") => {
                target = target.or_else(|| oldest_target(value));
            }
            _ => {}
        }
    }
    requires.or(poetry).or(target)
}

/// A TOML string without its quotes.
fn unquote(value: &str) -> &str {
    value.trim_matches(['"', '\''])
}

/// The oldest of target versions such as `"py39"`, `["py38", "py39"]` or `"3.9"`.
fn oldest_target(value: &str) -> Option<(u32, u32)> {
    value
        .split(',')
        .filter_map(|item| {
            let item = item.trim_matches(['[', ']', '"', '\'', ' ']);
            match item.strip_prefix("py") {
                Some(digits) if digits.len() >= 2 && digits.bytes().all(|b| b.is_ascii_digit()) => {
                    Some((digits[..1].parse().ok()?, digits[1..].parse().ok()?))
                }
                Some(_) => None,
                None => version(item),
            }
        })
        .min()
}

/// The oldest version a version specifier allows, such as `3.9` for `>=3.9,<4`, `^3.9` or
/// `~=3.9.2`, or `None` if it sets no lower bound. Of alternatives joined by `||`, the
/// oldest counts; of conditions that all hold, the newest lower bound.
fn lower_bound(specifier: &str) -> Option<(u32, u32)> {
    // `>= 3.9` is one condition, so spaces after an operator go.
    let mut joined = String::with_capacity(specifier.len());
    for c in specifier.chars() {
        if !(c == ' ' && joined.ends_with(['<', '>', '=', '!', '~', '^'])) {
            joined.push(c);
        }
    }
    joined
        .split("||")
        .map(|alternative| {
            alternative
                .split([',', ' '])
                .filter(|clause| !clause.is_empty())
                .filter_map(|clause| {
                    let clause = clause.trim();
                    if clause.starts_with(['<', '!']) {
                        return None;
                    }
                    version(clause.trim_start_matches(['>', '=', '~', '^', ' ']))
                })
                .max()
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .min()
}

/// A version written as `3`, `3.9`, `3.9.1` or `3.9.*`, as major and minor numbers.
fn version(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.trim().split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = match parts.next() {
        None | Some("*") => 0,
        Some(minor) => minor.parse().ok()?,
    };
    (2..10).contains(&major).then_some((major, minor))
}

/// Whether the checked file is known to run only on Python 3.`minor` or later. The rules
/// that call it must declare [`PYTHON_PROJECT`] as their project file.
pub(crate) fn at_least(cx: &Context<'_>, minor: u32) -> bool {
    cx.project().and_then(version).is_some_and(|v| v >= (3, minor))
}

/// Whether the module has `from __future__ import annotations`, which keeps annotations
/// from being evaluated, so that they may use the syntax of a later Python.
pub(crate) fn postponed_annotations(cx: &Context<'_>) -> bool {
    cx.text_has("__future__")
        && cx.text().lines().any(|line| {
            let line = line.trim();
            line.starts_with("from __future__ import")
                && line["from __future__ import".len()..]
                    .split([',', '(', ')', ' '])
                    .any(|name| name == "annotations")
        })
}

#[cfg(test)]
mod tests {
    use super::minimum;

    #[test]
    fn versions_of_project_files() {
        assert_eq!(minimum("[project]\nname = \"a\"\nrequires-python = \">=3.9\"\n"), "3.9");
        assert_eq!(minimum("[project]\nrequires-python = '>=3.10,<4.0'\n"), "3.10");
        assert_eq!(minimum("[project]\nrequires-python = \"~=3.8.1\"\n"), "3.8");
        assert_eq!(minimum("[project]\nrequires-python = \">= 3.11\"  # comment\n"), "3.11");
        assert_eq!(minimum("[project]\nrequires-python = \"<4\"\n"), "");
        assert_eq!(minimum("[tool.poetry.dependencies]\npython = \"^3.8\"\nrequests = \"*\"\n"), "3.8");
        assert_eq!(minimum("[tool.poetry.dependencies]\npython = \">=3.7 <4 || ^3.9\"\n"), "3.7");
        assert_eq!(minimum("[tool.poetry.dependencies]\npython = \">= 3.8, < 4\"\n"), "3.8");
        assert_eq!(minimum("[tool.poetry.dependencies]\npython = \"< 4 || >=3.9\"\n"), "");
        assert_eq!(minimum("[tool.black]\ntarget-version = [\"py39\", \"py38\", \"py310\"]\n"), "3.8");
        assert_eq!(minimum("[tool.ruff]\ntarget-version = \"py311\"\n"), "3.11");
        assert_eq!(minimum("[tool.mypy]\npython_version = \"3.9\"\n"), "3.9");
        assert_eq!(
            minimum("[project]\nrequires-python = \">=3.10\"\n[tool.ruff]\ntarget-version = \"py312\"\n"),
            "3.10"
        );
        assert_eq!(minimum("[build-system]\nrequires = [\"setuptools\"]\n"), "");
        assert_eq!(minimum("[options]\npackages = find:\npython_requires = >=3.7\n"), "3.7");
        assert_eq!(minimum("setup(\n    name=\"t\",\n    python_requires=\">= 3.11\",\n)\n"), "3.11");
        assert_eq!(minimum("setup(python_requires='>=2.7, !=3.0.*, !=3.1.*')"), "2.7");
        assert_eq!(minimum("setup(name='x')\n"), "");
    }
}
