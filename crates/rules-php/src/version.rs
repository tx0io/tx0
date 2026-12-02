//! The oldest PHP a file has to run on, from the `php` entry of `require` in the nearest
//! `composer.json`, else the `php` of `config.platform`.
//!
//! Rules that suggest syntax or a function of a later PHP ask for the version through
//! [`COMPOSER`], which the checker reads and keys into the cache. A `composer.json` without
//! the entry passes the question on to the one above it. Where no version is known, the
//! project may support any old PHP, so these rules stay silent.

use tx0_rule::{Context, ProjectFile};

/// The project file of the rules that depend on the language version.
pub(crate) const COMPOSER: ProjectFile =
    ProjectFile { names: &["composer.json"], fact: minimum, inherit: true };

/// The oldest PHP a `composer.json` allows, such as `7.4`, or an empty string if it says
/// nothing about it.
fn minimum(content: &str) -> String {
    // The text may be a package's file followed by those above it: the first that names a
    // version counts.
    objects(content, "require")
        .find_map(|require| string(require, "php"))
        .and_then(lower_bound)
        .or_else(|| {
            objects(content, "platform")
                .find_map(|platform| string(platform, "php"))
                .and_then(|v| version(v.trim()))
        })
        .map(|(major, minor)| format!("{major}.{minor}"))
        .unwrap_or_default()
}

/// The texts of the objects under the key `key` in `json`, braces included, in order.
fn objects<'a>(json: &'a str, key: &str) -> impl Iterator<Item = &'a str> {
    let quoted = format!("\"{key}\"");
    let starts: Vec<usize> = json.match_indices(&quoted).map(|(at, _)| at + quoted.len()).collect();
    starts.into_iter().filter_map(move |after| {
        let rest = json[after..].trim_start().strip_prefix(':')?.trim_start();
        if !rest.starts_with('{') {
            return None;
        }
        let mut depth = 0;
        let mut in_string = false;
        let mut escaped = false;
        for (i, c) in rest.char_indices() {
            match c {
                _ if escaped => escaped = false,
                '\\' if in_string => escaped = true,
                '"' => in_string = !in_string,
                '{' if !in_string => depth += 1,
                '}' if !in_string => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(&rest[..=i]);
                    }
                }
                _ => {}
            }
        }
        None
    })
}

/// The string under the key `key` directly in the object `json`.
fn string<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let quoted = format!("\"{key}\"");
    json.match_indices(&quoted).find_map(|(at, _)| {
        let rest = json[at + quoted.len()..].trim_start().strip_prefix(':')?.trim_start();
        rest.strip_prefix('"')?.split('"').next()
    })
}

/// The oldest version a Composer constraint allows, such as `7.4` for `^7.4 || ^8.0`,
/// `>=7.4 <9` or `~8.1.0`, or `None` if it sets no lower bound.
fn lower_bound(constraint: &str) -> Option<(u32, u32)> {
    let mut joined = String::with_capacity(constraint.len());
    for c in constraint.chars() {
        if !(c == ' ' && joined.ends_with(['<', '>', '=', '!', '~', '^'])) {
            joined.push(c);
        }
    }
    joined
        .split('|')
        .filter(|alternative| !alternative.trim().is_empty())
        .map(|alternative| {
            let alternative = alternative.trim();
            if let Some((low, _)) = alternative.split_once(" - ") {
                return version(low);
            }
            alternative
                .split([',', ' '])
                .filter(|clause| !clause.is_empty() && !clause.starts_with(['<', '!']))
                .filter_map(|clause| version(clause.trim_start_matches(['>', '=', '~', '^', 'v'])))
                .max()
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .min()
}

/// A version written as `8`, `8.1`, `8.1.2` or `8.1.*`, as major and minor numbers.
fn version(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.trim().split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = match parts.next() {
        None | Some("*" | "x") => 0,
        Some(minor) => minor.parse().ok()?,
    };
    (5..20).contains(&major).then_some((major, minor))
}

/// Whether the checked file is known to run only on PHP `version` or later. The rules that
/// call it must declare [`COMPOSER`] as their project file.
pub(crate) fn at_least(cx: &Context<'_>, version: (u32, u32)) -> bool {
    cx.project().and_then(self::version).is_some_and(|v| v >= version)
}

#[cfg(test)]
mod tests {
    use super::minimum;

    #[test]
    fn versions_of_composer_files() {
        assert_eq!(minimum(r#"{"name": "a/b", "require": {"php": ">=7.4", "ext-json": "*"}}"#), "7.4");
        assert_eq!(minimum("{\n  \"require\": {\n    \"php\": \"^7.4 || ^8.0\"\n  }\n}"), "7.4");
        assert_eq!(minimum(r#"{"require": {"php": "^8.0.2"}}"#), "8.0");
        assert_eq!(minimum(r#"{"require": {"php": ">= 8.1, <8.5"}}"#), "8.1");
        assert_eq!(minimum(r#"{"require": {"php": "~8.2.0"}}"#), "8.2");
        assert_eq!(minimum(r#"{"require": {"php": "7.4.* | 8.*"}}"#), "7.4");
        assert_eq!(minimum(r#"{"require": {"php": "7.1 - 8.3"}}"#), "7.1");
        assert_eq!(minimum(r#"{"require": {"php": "<9"}}"#), "");
        assert_eq!(minimum(r#"{"require-dev": {"php": ">=8.3"}, "require": {"ext-json": "*"}}"#), "");
        assert_eq!(minimum(r#"{"require": {"a/b": "^1"}, "config": {"platform": {"php": "8.1.2"}}}"#), "8.1");
        assert_eq!(minimum(r#"{"description": "\"require\": {", "require": {"php": "^8.1"}}"#), "8.1");
        assert_eq!(minimum("{}"), "");
        // pixelfed: alternatives joined by one bar.
        assert_eq!(minimum(r#"{"require": {"php": "^8.4|^8.5"}}"#), "8.4");
        // unopim: a package without the entry, read with the project's file after it.
        let package = r#"{"name": "unopim/laravel-product", "require": {}, "autoload": {}}"#;
        let project = r#"{"name": "unopim/unopim", "require": {"php": "^8.4.1", "ext-intl": "*"}}"#;
        assert_eq!(minimum(package), "");
        assert_eq!(minimum(&format!("{package}\n{project}")), "8.4");
    }
}
