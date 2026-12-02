//! The oldest Node a package has to run on, from `engines.node` in the nearest `package.json`
//! that has one.
//!
//! Rules that suggest syntax or a library function of a later Node ask for the version
//! through [`PACKAGE`], which the checker reads and keys into the cache. A `package.json`
//! without `engines.node` passes the question on to the one above it. Where the range names
//! an older Node than the suggestion needs, the rule stays silent; where nothing is known,
//! it reports as before. Syntax is only a question for JavaScript files that run as written:
//! TypeScript compiles it down to its own target, and so does Babel for JavaScript where the
//! package or a directory above it configures Babel (`babel.config.*`, `.babelrc*` or a
//! `babel` key in `package.json`) or checks Flow types (`flow-bin`). Library functions are
//! a question either way.

use tx0_rule::{Context, ProjectFile};

/// The project file of the rules that depend on the Node version.
pub(crate) const PACKAGE: ProjectFile = ProjectFile {
    names: &[
        "package.json",
        "babel.config.js",
        "babel.config.cjs",
        "babel.config.mjs",
        "babel.config.json",
        ".babelrc",
        ".babelrc.json",
        ".babelrc.js",
        ".babelrc.cjs",
    ],
    fact: minimum,
    inherit: true,
};

/// The oldest Node an `engines.node` range allows, such as `10.16`, followed by ` compiled`
/// where Babel compiles the sources, or an empty string if no file names one. The text is
/// that of a package's files followed by those of the directories above it; until one of
/// them shows a compile step the fact is tentative, so that the root's are read as well.
fn minimum(content: &str) -> String {
    let Some((major, minor)) = engines_node(content).and_then(lower_bound) else { return String::new() };
    if compiled(content) { format!("{major}.{minor} compiled") } else { format!("{major}.{minor}?") }
}

/// Whether the text of project files shows that Babel compiles the JavaScript sources: the
/// `presets` or Babel `plugins` of a configuration, a `babel` key in `package.json`, or Flow,
/// whose types only Babel strips. Babel as a dependency alone does not count, since it is
/// often there for the tests.
fn compiled(content: &str) -> bool {
    // The value after a key `name`, if it is an array or an object.
    let values = |name: &'static str| {
        content.match_indices(name).filter_map(move |(at, _)| {
            let rest = content[at + name.len()..].trim_start_matches(['"', '\'', ' ']);
            let rest = rest.strip_prefix(':')?.trim_start();
            rest.starts_with(['[', '{']).then_some(rest)
        })
    };
    let babel_plugin = |rest: &str| {
        let head = &rest[..rest.char_indices().nth(300).map_or(rest.len(), |(i, _)| i)];
        head.contains("@babel/") || head.contains("babel-plugin")
    };
    values("presets").next().is_some()
        || values("plugins").any(babel_plugin)
        || values("\"babel\"").next().is_some()
        || content.contains("\"flow-bin\"")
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
    cx.project().and_then(|fact| version(fact.split(' ').next()?))
}

/// Whether the checked file is known to run on a Node before `version`. The rules that call
/// it must declare [`PACKAGE`] as their project file.
pub(crate) fn api_before(cx: &Context<'_>, version: (u32, u32)) -> bool {
    known(cx).is_some_and(|v| v < version)
}

/// Whether the checked file is JavaScript that runs as written on a Node known to be before
/// `version`, which does not have syntax of that version.
pub(crate) fn syntax_before(cx: &Context<'_>, version: (u32, u32)) -> bool {
    javascript(cx.path())
        && cx.project().is_some_and(|f| !f.ends_with(" compiled"))
        && api_before(cx, version)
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
        assert_eq!(minimum(r#"{"name": "express-session", "engines": {"node": ">= 0.8.0"}}"#), "0.8?");
        assert_eq!(minimum(r#"{"engines": {"node": ">= 10.16.0"}}"#), "10.16?");
        assert_eq!(minimum(r#"{"engines": {"node": ">=10.0.0"}, "scripts": {}}"#), "10.0?");
        assert_eq!(minimum(r#"{"engines": {"npm": ">=7", "node": "^14.18.0 || >=16.0.0"}}"#), "14.18?");
        assert_eq!(minimum(r#"{"engines": {"node": "18.x"}}"#), "18.0?");
        assert_eq!(minimum(r#"{"engines": {"node": "<20"}}"#), "");
        assert_eq!(minimum(r#"{"engines": {"vscode": "^1.80.0"}}"#), "");
        assert_eq!(minimum(r#"{"name": "a", "dependencies": {"node": "1.0.0"}}"#), "");
        assert_eq!(minimum("{}"), "");
    }

    #[test]
    fn compile_steps() {
        let package = r#"{"name": "react-reconciler", "engines": {"node": ">=0.10.0"}}"#;
        // React: the root's babel.config.js and flow-bin, read after the package.
        let config =
            "'use strict';\nmodule.exports = {\n  plugins: [\n    '@babel/plugin-syntax-jsx',\n  ],\n};\n";
        assert_eq!(minimum(&format!("{package}\n{config}")), "0.10 compiled");
        let root = r#"{"private": true, "devDependencies": {"flow-bin": "^0.200.0"}}"#;
        assert_eq!(minimum(&format!("{package}\n{root}")), "0.10 compiled");
        assert_eq!(
            minimum(&format!("{package}\nmodule.exports = {{ presets: [['@babel/preset-env']] }};")),
            "0.10 compiled"
        );
        assert_eq!(minimum(&format!("{package}\n{{\"babel\": {{\"presets\": []}}}}")), "0.10 compiled");
        // webpack and socket.io have Babel for their tests only, and eslint plugins are not Babel's.
        let tests_only = r#"{"engines": {"node": ">=10.13.0"}, "devDependencies": {"@babel/core": "^7", "@babel/preset-env": "^7"}}"#;
        assert_eq!(minimum(tests_only), "10.13?");
        let eslint = r#"{"engines": {"node": ">=10"}, "eslintConfig": {"plugins": ["node"]}}"#;
        assert_eq!(minimum(eslint), "10.0?");
    }

    #[test]
    fn javascript_paths() {
        assert!(javascript("lib/a.js") && javascript("a.cjs") && javascript("a.mjs") && javascript("a.jsx"));
        assert!(!javascript("a.ts") && !javascript("a.tsx") && !javascript("example"));
    }
}
