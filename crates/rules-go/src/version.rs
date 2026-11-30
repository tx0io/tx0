//! The Go version a file is written for, from the `go` line of the nearest `go.mod`.
//!
//! Some rules depend on it: before Go 1.22, the variables of a `for` loop are shared by all
//! iterations, so closures and pointers that outlive an iteration see later values. Rules
//! ask for the version through [`GO_MOD`], which the checker reads and keys into the cache,
//! so a change of the `go` line checks the files again. A file without a `go.mod` above it
//! has no known version, and rules then assume a current one.

use tx0_rule::{Context, ProjectFile};

/// The project file of the rules that depend on the language version.
pub(crate) const GO_MOD: ProjectFile = ProjectFile { names: &["go.mod"], fact: go_line };

/// The version of the `go` directive of a `go.mod`, such as `1.21` or `1.22.3`, or an empty
/// string if it has none.
fn go_line(content: &str) -> String {
    content
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default().trim())
        .find_map(|line| line.strip_prefix("go ").map(str::trim))
        .unwrap_or_default()
        .to_owned()
}

/// The language version of the checked file as major and minor numbers, if a `go.mod`
/// gives one.
pub(crate) fn version(cx: &Context<'_>) -> Option<(u32, u32)> {
    let line = cx.project()?;
    let mut parts = line.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()?;
    Some((major, minor))
}

/// Whether the checked file is written for a Go version before the given minor version of
/// Go 1. Unknown versions are taken to be current.
pub(crate) fn before(cx: &Context<'_>, minor: u32) -> bool {
    version(cx).is_some_and(|(major, m)| major == 1 && m < minor)
}

#[cfg(test)]
mod tests {
    use super::go_line;

    #[test]
    fn go_lines() {
        assert_eq!(go_line("module example.com/m\n\ngo 1.21\n\nrequire x v1\n"), "1.21");
        assert_eq!(go_line("module m\ngo 1.22.3 // pinned\n"), "1.22.3");
        assert_eq!(go_line("module m\n"), "");
        assert_eq!(go_line("module m\ntoolchain go1.23\n"), "");
    }
}
