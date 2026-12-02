//! The oldest Node a package has to run on, from `engines.node` in the nearest `package.json`
//! that has one.
//!
//! Rules that suggest syntax or a library function of a later Node ask for the version
//! through [`PACKAGE`], which the checker reads and keys into the cache. A `package.json`
//! without `engines.node` passes the question on to the one above it. Where the range names
//! an older Node than the suggestion needs, the rule stays silent; where nothing is known,
//! it reports as before. Syntax is only a question for JavaScript files: TypeScript compiles
//! it down to its own target.

use tx0_rule::{Context, ProjectFile};

/// The project file of the rules that depend on the Node version.
pub(crate) const PACKAGE: ProjectFile =
    ProjectFile { names: &["package.json"], fact: minimum, inherit: true };

/// The oldest Node an `engines.node` range allows, such as `10.16`, or an empty string if
/// the file has none.
fn minimum(content: &str) -> String {
    engines_node(content)
        .and_then(lower_bound)
        .map(|(major, minor)| format!("{major}.{minor}"))
        .unwrap_or_default()
}

/// The string of `node` in the first `engines` object of `json` that has one.
fn engines_node(json: &str) -> Option<&str> {
    json.match_indices("\"engines\"").find_map(|(at, key)| {
        let rest = json[at + key.len()..].trim_start().strip_prefix(':')?.trim_start();
        let body = &rest[..rest.find('}')?];
        let (_, after) = body.split_once("\"node\"")?;
        after.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?.split('"').next()
    })
}

/// The oldest version a semver range allows, such as `10.16` for `>=10.16.0`, for
/// `^14.18 || >=16` and for `0.8.x`, or `None` if it sets no lower bound.
fn lower_bound(range: &str) -> Option<(u32, u32)> {
    let mut joined = String::with_capacity(range.len());
    for c in range.chars() {
        if !(c == ' ' && joined.ends_with(['<', '>', '=', '~', '^'])) {
            joined.push(c);
        }
    }
    joined
        .split("||")
        .map(|alternative| {
            let alternative = alternative.trim();
            if let Some((low, _)) = alternative.split_once(" - ") {
                return version(low);
            }
            alternative
                .split(' ')
                .filter(|clause| !clause.is_empty() && !clause.starts_with('<'))
                .filter_map(|clause| version(clause.trim_start_matches(['>', '=', '~', '^', 'v'])))
                .max()
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .min()
}

/// A version written as `10`, `10.16`, `10.16.0` or `0.8.x`, as major and minor.
fn version(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.trim().split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = match parts.next() {
        None | Some("x" | "X" | "*") => 0,
        Some(minor) => minor.parse().ok()?,
    };
    Some((major, minor))
}

/// The oldest Node of the checked file, if a `package.json` names one.
fn known(cx: &Context<'_>) -> Option<(u32, u32)> {
    cx.project().and_then(version)
}

/// Whether the checked file is known to run on a Node before `version`. The rules that call
/// it must declare [`PACKAGE`] as their project file.
pub(crate) fn api_before(cx: &Context<'_>, version: (u32, u32)) -> bool {
    known(cx).is_some_and(|v| v < version)
}

/// Whether the checked file is JavaScript known to run on a Node before `version`, which
/// does not have syntax of that version.
pub(crate) fn syntax_before(cx: &Context<'_>, version: (u32, u32)) -> bool {
    javascript(cx.path()) && api_before(cx, version)
}

/// Whether a path is that of a JavaScript file, which runs as written.
fn javascript(path: &str) -> bool {
    let extension = path.rsplit_once('.').map_or("", |(_, e)| e);
    matches!(extension, "js" | "mjs" | "cjs" | "jsx")
}

/// Whether `require("node:fs")` works on the checked file's oldest Node: from 14.18 in the
/// 14 line and from 16.0 on. Unknown versions count as having it.
pub(crate) fn node_protocol_missing(cx: &Context<'_>) -> bool {
    known(cx).is_some_and(|v| v < (14, 18) || ((15, 0)..(16, 0)).contains(&v))
}

#[cfg(test)]
mod tests {
    use super::{javascript, minimum};

    #[test]
    fn versions_of_package_files() {
        assert_eq!(minimum(r#"{"name": "express-session", "engines": {"node": ">= 0.8.0"}}"#), "0.8");
        assert_eq!(minimum(r#"{"engines": {"node": ">= 10.16.0"}}"#), "10.16");
        assert_eq!(minimum(r#"{"engines": {"node": ">=10.0.0"}, "scripts": {}}"#), "10.0");
        assert_eq!(minimum(r#"{"engines": {"npm": ">=7", "node": "^14.18.0 || >=16.0.0"}}"#), "14.18");
        assert_eq!(minimum(r#"{"engines": {"node": "18.x"}}"#), "18.0");
        assert_eq!(minimum(r#"{"engines": {"node": "<20"}}"#), "");
        assert_eq!(minimum(r#"{"engines": {"vscode": "^1.80.0"}}"#), "");
        assert_eq!(minimum(r#"{"name": "a", "dependencies": {"node": "1.0.0"}}"#), "");
        assert_eq!(minimum("{}"), "");
    }

    #[test]
    fn javascript_paths() {
        assert!(javascript("lib/a.js") && javascript("a.cjs") && javascript("a.mjs") && javascript("a.jsx"));
        assert!(!javascript("a.ts") && !javascript("a.tsx") && !javascript("example"));
    }
}
