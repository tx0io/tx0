//! `cargo xtask release <version>` prepares a release commit: it sets the workspace version
//! in `Cargo.toml` and the exact versions its workspace crates require of each other, the
//! versions of the workspace crates in `Cargo.lock` (the release build
//! runs with `--locked`), and gives the changes under `## Unreleased` in `CHANGELOG.md` a
//! section of their own, which the release workflow turns into the release notes.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn run(root: &Path, version: &str) -> Vec<String> {
    let days = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400);
    prepare(root, version, &date(days))
}

/// A change to the text of one file.
type Change<'a> = Box<dyn Fn(&str) -> Result<String, String> + 'a>;

fn prepare(root: &Path, version: &str, date: &str) -> Vec<String> {
    if !is_version(version) {
        return vec![format!("`{version}` is not a version like 1.2.3 or 1.2.3-alpha.1")];
    }
    let changes: [(&str, Change); 3] = [
        ("Cargo.toml", Box::new(|text| manifest(text, version))),
        ("Cargo.lock", Box::new(|text| Ok(lock(text, version)))),
        ("CHANGELOG.md", Box::new(|text| changelog(text, version, date))),
    ];
    // All three files are changed, or none.
    let mut problems = Vec::new();
    let mut texts = Vec::new();
    for (path, change) in &changes {
        match fs::read_to_string(root.join(path))
            .map_err(|e| format!("cannot read {path}: {e}"))
            .and_then(|t| change(&t))
        {
            Ok(text) => texts.push((*path, text)),
            Err(problem) => problems.push(problem),
        }
    }
    if problems.is_empty() {
        for (path, text) in texts {
            if let Err(error) = fs::write(root.join(path), text) {
                problems.push(format!("cannot write {path}: {error}"));
            }
        }
    }
    problems
}

/// `MAJOR.MINOR.PATCH` with an optional pre-release such as `-alpha.1`; no build metadata,
/// since the tag and the package registries would drop it.
fn is_version(text: &str) -> bool {
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (text, None),
    };
    let numbers: Vec<&str> = core.split('.').collect();
    let number = |n: &&str| {
        !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (n.len() == 1 || !n.starts_with('0'))
    };
    let identifier = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    numbers.len() == 3 && numbers.iter().all(number) && pre.is_none_or(|p| p.split('.').all(identifier))
}

/// The manifest with `version` in `[workspace.package]`, and as the exact requirement
/// (`version = "=..."`) of every dependency on a path in `[workspace.dependencies]`, which
/// crates.io needs to resolve the crates of the workspace against each other.
fn manifest(text: &str, version: &str) -> Result<String, String> {
    let mut section = "";
    let mut done = false;
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if line.starts_with('[') {
            section = line.trim_end();
        }
        if section == "[workspace.package]" && !done && line.starts_with("version = ") {
            out.push_str("version = \"");
            out.push_str(version);
            out.push_str("\"\n");
            done = true;
        } else if section == "[workspace.dependencies]" && line.contains("path = ") {
            out.push_str(&pinned(line, version));
        } else {
            out.push_str(line);
        }
    }
    if done { Ok(out) } else { Err("Cargo.toml has no version in [workspace.package]".to_owned()) }
}

/// `line` with the value of its `version = "=..."` replaced by `version`, or unchanged when it
/// has none.
fn pinned(line: &str, version: &str) -> String {
    const KEY: &str = "version = \"=";
    let Some(start) = line.find(KEY).map(|at| at + KEY.len()) else { return line.to_owned() };
    let Some(len) = line[start..].find('"') else { return line.to_owned() };
    format!("{}{version}{}", &line[..start], &line[start + len..])
}

/// The lock file with `version` for every package of the workspace, which are the packages
/// without a `source`.
fn lock(text: &str, version: &str) -> String {
    let mut blocks: Vec<String> = text.split("[[package]]").map(str::to_owned).collect();
    for block in blocks.iter_mut().skip(1) {
        if block.contains("\nsource = ") {
            continue;
        }
        *block = block
            .split_inclusive('\n')
            .map(|line| {
                if line.starts_with("version = ") {
                    format!("version = \"{version}\"\n")
                } else {
                    line.to_owned()
                }
            })
            .collect();
    }
    blocks.join("[[package]]")
}

/// The changelog with a section for `version`. The entries under `## Unreleased` move into
/// it and an empty `## Unreleased` stays on top. A changelog that already has the section is
/// left as it is, so the task can be run again.
fn changelog(text: &str, version: &str, date: &str) -> Result<String, String> {
    if has_section(text, version) {
        return Ok(text.to_owned());
    }
    let Some(at) = text.find("\n## Unreleased\n") else {
        return Err(format!(
            "CHANGELOG.md has neither a section for {version} nor one called `## Unreleased`"
        ));
    };
    let heading = at + "\n## Unreleased\n".len();
    Ok(format!("{}\n## {version} - {date}\n{}", &text[..heading], &text[heading..]))
}

/// Whether `text` has a heading `## <version>` or `## [<version>]`, followed by the end of
/// the line, a space or ` - <date>`.
fn has_section(text: &str, version: &str) -> bool {
    text.lines().filter_map(|line| line.strip_prefix("## ")).any(|title| {
        let title = match title.strip_prefix('[').and_then(|t| t.split_once(']')) {
            Some((inner, rest)) => format!("{inner}{rest}"),
            None => title.to_owned(),
        };
        title.strip_prefix(version).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

/// `YYYY-MM-DD` of the day `days` after 1970-01-01, in the proleptic Gregorian calendar.
fn date(days: u64) -> String {
    // Howard Hinnant's days_from_civil, inverted: eras of 400 years with March as first month.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tx0_testkit::TempDir;

    use super::{changelog, date, has_section, is_version, lock, manifest, prepare};

    const MANIFEST: &str = "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[workspace.dependencies]\nblake3 = { version = \"1.8\" }\ntx0-sys = { path = \"crates/sys\", version = \"=0.0.0\" }\ntx0-testkit = { path = \"crates/testkit\" }\n\n[package]\nversion = \"9.9.9\"\n";

    const LOCK: &str = "version = 4\n\n[[package]]\nname = \"blake3\"\nversion = \"1.8.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\n[[package]]\nname = \"tx0-sys\"\nversion = \"0.0.0\"\ndependencies = [\n \"blake3\",\n]\n";

    const CHANGELOG: &str = "# Changelog\n\nIntro.\n\n## Unreleased\n\n### Added\n\n- Things.\n\n## 0.1.0 - 2026-01-01\n\n- Old.\n";

    #[test]
    fn versions_are_semantic_versions_without_build_metadata() {
        for good in ["0.0.0", "1.2.3", "10.20.30", "0.1.0-alpha.1", "1.0.0-rc.1", "0.0.0-rc.ci1", "1.0.0-x-y"]
        {
            assert!(is_version(good), "{good}");
        }
        for bad in
            ["", "1", "1.2", "1.2.3.4", "01.2.3", "1.2.3-", "1.2.3-a..b", "1.2.3+build", "v1.2.3", "1.2.x"]
        {
            assert!(!is_version(bad), "{bad}");
        }
    }

    #[test]
    fn the_workspace_version_is_set_and_nothing_else() {
        let out = manifest(MANIFEST, "1.2.3").unwrap();
        assert_eq!(
            out,
            MANIFEST.replacen("version = \"0.0.0\"", "version = \"1.2.3\"", 1).replacen(
                "version = \"=0.0.0\"",
                "version = \"=1.2.3\"",
                1
            )
        );
        assert!(manifest("[package]\nversion = \"1\"\n", "1.2.3").is_err());
    }

    #[test]
    fn only_workspace_packages_change_in_the_lock_file() {
        let out = lock(LOCK, "0.1.0-alpha.1");
        assert_eq!(out, LOCK.replace("version = \"0.0.0\"", "version = \"0.1.0-alpha.1\""));
        assert!(out.contains("version = \"1.8.0\"") && out.starts_with("version = 4\n"));
    }

    #[test]
    fn unreleased_changes_get_a_section_of_their_own() {
        let out = changelog(CHANGELOG, "0.2.0", "2026-11-27").unwrap();
        assert_eq!(
            out,
            "# Changelog\n\nIntro.\n\n## Unreleased\n\n## 0.2.0 - 2026-11-27\n\n### Added\n\n- Things.\n\n## 0.1.0 - 2026-01-01\n\n- Old.\n"
        );
        assert_eq!(changelog(&out, "0.2.0", "2030-01-01").unwrap(), out, "running it again changes nothing");
        assert!(changelog("# Changelog\n", "0.2.0", "2026-11-27").is_err());
    }

    #[test]
    fn sections_are_found_by_their_exact_version() {
        let text = "## Unreleased\n## 0.1.0 - 2026-01-01\n## [0.2.0] - 2026-02-01\n## 0.3.0\n";
        for version in ["0.1.0", "0.2.0", "0.3.0"] {
            assert!(has_section(text, version), "{version}");
        }
        for version in ["0.1", "0.1.0-alpha.1", "1.0", "Unreleased "] {
            assert!(!has_section(text, version), "{version}");
        }
    }

    #[test]
    fn days_become_dates() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(59), "1970-03-01");
        assert_eq!(date(11_016), "2000-02-29");
        assert_eq!(date(20_784), "2026-11-27");
        assert_eq!(date(2_932_896), "9999-12-31");
    }

    #[test]
    fn a_release_changes_all_three_files_or_reports_why_not() {
        let dir = TempDir::new();
        let root = dir.path();
        fs::write(root.join("Cargo.toml"), MANIFEST).unwrap();
        fs::write(root.join("Cargo.lock"), LOCK).unwrap();
        fs::write(root.join("CHANGELOG.md"), CHANGELOG).unwrap();
        assert_eq!(prepare(root, "0.2.0", "2026-11-27"), Vec::<String>::new());
        assert!(
            fs::read_to_string(root.join("Cargo.toml")).unwrap().contains("version = \"0.2.0\"\nedition")
        );
        assert!(
            fs::read_to_string(root.join("Cargo.lock"))
                .unwrap()
                .contains("name = \"tx0-sys\"\nversion = \"0.2.0\"")
        );
        assert!(fs::read_to_string(root.join("CHANGELOG.md")).unwrap().contains("## 0.2.0 - 2026-11-27\n"));

        assert_eq!(prepare(root, "0.2", "2026-11-27").len(), 1);
        fs::remove_file(root.join("Cargo.lock")).unwrap();
        fs::write(root.join("CHANGELOG.md"), "# Changelog\n").unwrap();
        let problems = prepare(root, "0.3.0", "2026-11-27");
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].starts_with("cannot read Cargo.lock"), "{problems:?}");
        assert!(problems[1].contains("neither a section for 0.3.0"), "{problems:?}");
        assert!(
            fs::read_to_string(root.join("Cargo.toml")).unwrap().contains("version = \"0.2.0\""),
            "nothing written"
        );
    }
}
