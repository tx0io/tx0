//! The oldest Rust a crate has to build with, from the nearest `Cargo.toml`: its
//! `rust-version`, or else the first release of its `edition`.
//!
//! Rules that suggest a method of a later Rust ask for the version through [`CARGO`],
//! which the checker reads and keys into the cache. A manifest that takes its
//! `rust-version` from the workspace (`rust-version.workspace = true`) is read together with
//! the manifests above it, where `[workspace.package]` sets it. Where no version is known,
//! these rules stay silent.

use tx0_rule::{Context, ProjectFile};

/// The project file of the rules that depend on the language version.
pub(crate) const CARGO: ProjectFile = ProjectFile { names: &["Cargo.toml"], fact: minimum, inherit: true };

/// The minor version of the oldest Rust 1 a manifest allows, such as `70`, or an empty
/// string if it says nothing about it.
fn minimum(content: &str) -> String {
    let mut section = "";
    let (mut rust_version, mut edition, mut inherited) = (None, None, false);
    for line in content.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']', ' ']);
            continue;
        }
        if !matches!(section, "package" | "workspace.package") {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim().trim_matches(['"', '\'']);
        match key.trim() {
            "rust-version.workspace" => inherited = true,
            "rust-version" if value.contains("workspace") => inherited = true,
            "rust-version" => rust_version = rust_version.or_else(|| minor(value)),
            "edition" => {
                edition = edition.or(match value {
                    "2018" => Some(31),
                    "2021" => Some(56),
                    "2024" => Some(85),
                    _ => None,
                });
            }
            _ => {}
        }
    }
    // A version taken from the workspace is not the edition's: the manifests above say it.
    let edition = edition.filter(|_| !inherited);
    rust_version.or(edition).map(|m| m.to_string()).unwrap_or_default()
}

/// The minor version of `1.70` or `1.70.1`.
fn minor(version: &str) -> Option<u32> {
    let mut parts = version.split('.');
    (parts.next()? == "1").then_some(())?;
    parts.next()?.parse().ok()
}

/// Whether the checked file is known to build only with Rust 1.`minor` or later. The rules
/// that call it must declare [`CARGO`] as their project file.
pub(crate) fn at_least(cx: &Context<'_>, minor: u32) -> bool {
    cx.project().and_then(|v| v.parse::<u32>().ok()).is_some_and(|v| v >= minor)
}

#[cfg(test)]
mod tests {
    use super::minimum;

    #[test]
    fn versions_of_manifests() {
        assert_eq!(minimum("[package]\nname = \"a\"\nedition = \"2021\"\nrust-version = \"1.70\"\n"), "70");
        assert_eq!(minimum("[package]\nname = \"a\"\nedition = \"2021\"\n"), "56");
        assert_eq!(minimum("[package]\nedition = \"2024\"\n"), "85");
        assert_eq!(minimum("[package]\nrust-version = \"1.82.0\" # MSRV\n"), "82");
        // A member that inherits, read with the workspace manifest after it.
        let member = "[package]\nname = \"m\"\nrust-version.workspace = true\nedition = \"2021\"\n";
        assert_eq!(minimum(member), "");
        let root = "[workspace]\nmembers = [\"m\"]\n\n[workspace.package]\nrust-version = \"1.65\"\nedition = \"2021\"\n";
        assert_eq!(minimum(&format!("{member}\n{root}")), "65");
        assert_eq!(minimum("[dependencies]\nedition = \"2024\"\n"), "");
        assert_eq!(minimum("[workspace]\nmembers = []\n"), "");
    }
}
