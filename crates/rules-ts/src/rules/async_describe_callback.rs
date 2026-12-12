use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::{info, testing};

/// Test frameworks call the callback of `describe` synchronously to collect its tests. An
/// async callback returns at its first `await`, and tests registered after it are lost or
/// attached to another suite. Jest rejects such callbacks.
///
/// Reported are async functions given to `describe`, `context` or `suite`. Vitest awaits
/// the callback while it collects, so a file that imports `vitest` is left alone, and so is
/// a file that Vitest runs in a package that names it (in `package.json` or a
/// `vitest.config.*` of its directory or one above): one that matches the `include`
/// patterns of the config, or Vitest's own patterns (`*.test.ts`, `*.spec.js` and the like)
/// where the config names none. The test runner of Node.js, `node:test`, awaits the
/// callback too, so a file that imports it is left alone as well. A Mocha spec such as `UI/Login_spec.js` in a package whose
/// unit tests run on Vitest is still reported.
pub(crate) struct AsyncDescribeCallback(RuleInfo);

impl AsyncDescribeCallback {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-describe-callback",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a suite callback is async, but suites are collected synchronously",
        ))
    }
}

const VITEST: &str = "vitest";

/// The project files that show whether the tests run on Vitest.
const RUNNER: ProjectFile = ProjectFile {
    names: &[
        "package.json",
        "vitest.config.ts",
        "vitest.config.mts",
        "vitest.config.cts",
        "vitest.config.js",
        "vitest.config.mjs",
        "vitest.config.cjs",
        "vitest.workspace.ts",
        "vitest.workspace.js",
    ],
    fact: runner,
    inherit: true,
};

/// Vitest's own test file patterns, for a config that names none.
const DEFAULT_INCLUDE: &str = "**/*.{test,spec}.{,c,m}{j,t}s{,x}";

/// `vitest` when the text of the project files names Vitest, followed by a line for each
/// `include` pattern the config names, else nothing, so that the directories above are
/// asked.
fn runner(content: &str) -> String {
    let named = ["\"vitest\"", "\"vitest ", "\"vitest/", "'vitest'", "'vitest/"];
    if !named.iter().any(|n| content.contains(n)) {
        return String::new();
    }
    let mut fact = VITEST.to_owned();
    for pattern in include_patterns(content) {
        fact.push('\n');
        fact.push_str(&pattern);
    }
    fact
}

/// The string literals in the lists after `include:` of a config, such as
/// `include: ['src/**/*.test.ts']`. The key of `package.json`, `"include":`, is not one.
fn include_patterns(content: &str) -> Vec<String> {
    let mut patterns = Vec::new();
    let mut rest = content;
    while let Some(at) = rest.find("include") {
        let before = rest[..at].chars().next_back();
        rest = &rest[at + "include".len()..];
        if before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '"' | '\'')) {
            continue;
        }
        let Some(list) = rest.trim_start().strip_prefix(':').map(str::trim_start) else { continue };
        let Some(list) = list.strip_prefix('[') else { continue };
        // The quoted items up to the `]` that closes the list; a pattern may hold `[tj]`.
        let mut items = list;
        loop {
            items = items.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
            let Some(quote) = items.chars().next().filter(|c| matches!(c, '\'' | '"' | '`')) else { break };
            let Some(close) = items[1..].find(quote) else { break };
            let pattern = items[1..=close].trim_start_matches("./");
            if !pattern.is_empty() && !pattern.contains('\n') {
                patterns.push(pattern.to_owned());
            }
            items = &items[close + 2..];
        }
        rest = items;
    }
    patterns
}

/// Whether Vitest runs the file at `path` by the patterns of the fact: a pattern matches the
/// path or a tail of it that starts at a directory, as the config may sit in a directory
/// above the root of the check or below it.
fn vitest_runs(fact: &str, path: &str) -> bool {
    let mut patterns: Vec<&str> = fact.lines().skip(1).collect();
    if patterns.is_empty() {
        patterns.push(DEFAULT_INCLUDE);
    }
    let path = path.replace('\\', "/");
    let tails: Vec<&str> =
        std::iter::once(path.as_str()).chain(path.match_indices('/').map(|(i, _)| &path[i + 1..])).collect();
    patterns.iter().flat_map(|p| braces(p)).any(|pattern| {
        let pattern = pattern.strip_prefix("**/").unwrap_or(&pattern).to_owned();
        tails.iter().any(|tail| {
            tx0_glob::glob_match(pattern.as_bytes(), tail.as_bytes())
                || tx0_glob::glob_match(format!("**/{pattern}").as_bytes(), tail.as_bytes())
        })
    })
}

/// The patterns a glob with `{a,b}` alternatives stands for, at most 64 of them.
fn braces(pattern: &str) -> Vec<String> {
    let Some(open) = pattern.find('{') else { return vec![pattern.to_owned()] };
    let Some(close) = pattern[open..].find('}').map(|i| open + i) else { return vec![pattern.to_owned()] };
    let (head, tail) = (&pattern[..open], &pattern[close + 1..]);
    let mut out = Vec::new();
    for choice in pattern[open + 1..close].split(',') {
        for rest in braces(tail) {
            if out.len() < 64 {
                out.push(format!("{head}{choice}{rest}"));
            }
        }
    }
    out
}

impl Default for AsyncDescribeCallback {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncDescribeCallback {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(RUNNER)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::syntax::imports_module(cx, |spec| spec == "vitest" || spec.starts_with("vitest/"))
            || uses_node_test(cx)
        {
            return;
        }
        // Asked once, at the first async suite callback, as most files have none.
        let mut on_vitest = None;
        for found in testing::test_calls(cx) {
            if found.role != testing::Role::Suite {
                continue;
            }
            let Some(callback) = found.callback().filter(|f| crate::syntax::is_async_function(*f)) else {
                continue;
            };
            let Some(keyword) = callback.child_token(tx0_ts::kind::ASYNC_KW) else { continue };
            let project = cx.project();
            let path = cx.path();
            if *on_vitest.get_or_insert_with(|| {
                project.is_some_and(|fact| fact.starts_with(VITEST) && vitest_runs(fact, path))
            }) {
                return;
            }
            cx.report_span(
                crate::syntax::token_span(keyword),
                crate::symbol(found.call),
                "this suite callback is async, but suites are collected synchronously",
            )
            .emit();
        }
    }
}

/// Whether the file takes its test functions from `node:test`: with `import`, or with a
/// `require` outside of any function. A `require("node:test")` inside a test is a value the
/// test looks at (node-red's module loader specs, which run on Mocha), not the runner.
fn uses_node_test(cx: &Context<'_>) -> bool {
    use tx0_ts::kind::{ARG_LIST, CALL_EXPR, IMPORT_DECL, STRING};
    let node_test = |t: tx0_syntax::SyntaxToken<'_>| {
        t.kind() == STRING && crate::syntax::string_value(t.text()).is_some_and(|s| s == "node:test")
    };
    cx.nodes_of(IMPORT_DECL).filter_map(|d| d.child_token(STRING)).any(node_test)
        || cx.nodes_of(CALL_EXPR).any(|call| {
            call.first_child().is_some_and(|callee| callee.text() == b"require")
                && call
                    .child(ARG_LIST)
                    .and_then(tx0_syntax::SyntaxNode::first_child)
                    .and_then(tx0_syntax::SyntaxNode::first_token)
                    .is_some_and(node_test)
                && crate::syntax::enclosing_function(call).is_none()
        })
}

#[cfg(test)]
mod tests {
    use super::{braces, runner, vitest_runs};

    #[test]
    fn project_files_that_name_vitest() {
        assert_eq!(runner(r#"{"devDependencies": {"vitest": "^3.0.0"}}"#), "vitest");
        assert_eq!(runner(r#"{"scripts": {"test": "vitest run"}}"#), "vitest");
        assert_eq!(runner("import { defineConfig } from 'vitest/config';"), "vitest");
        assert_eq!(runner(r#"{"devDependencies": {"jest": "^29.0.0"}}"#), "");
        assert_eq!(runner(r#"{"devDependencies": {"vitest-mock-extended": "^2.0.0"}}"#), "");
        assert_eq!(runner(r#"{"devDependencies": {"vitest": "1"}, "include": ["x"]}"#), "vitest");
        let config = "import { defineConfig } from 'vitest/config';\n\
                      export default defineConfig({ test: { include: [\n\
                      'plugins/*/vue/**/*.spec.[tj]s', \"./src/**/*.test.ts\",\n] } });";
        assert_eq!(runner(config), "vitest\nplugins/*/vue/**/*.spec.[tj]s\nsrc/**/*.test.ts");
    }

    #[test]
    fn files_vitest_runs() {
        assert_eq!(braces("a.{x,y}.{,c}js").len(), 4);
        // Vitest's own patterns without a config that names any.
        assert!(vitest_runs("vitest", "test/api.test.ts"));
        assert!(vitest_runs("vitest", "src/a.spec.mjs"));
        assert!(vitest_runs("vitest", "a.test.tsx"));
        assert!(!vitest_runs("vitest", "tests/UI/specs/PeriodSelector_spec.js"));
        assert!(!vitest_runs("vitest", "test/api.ts"));
        // The patterns of the config, matched from any directory of the path.
        let fact = "vitest\nplugins/*/vue/**/*.spec.[tj]s";
        assert!(vitest_runs(fact, "plugins/CoreHome/vue/src/Menu.spec.ts"));
        assert!(vitest_runs(fact, "web/plugins/CoreHome/vue/src/Menu.spec.ts"));
        assert!(!vitest_runs(fact, "plugins/SitesManager/tests/UI/SitesManager_spec.js"));
        assert!(!vitest_runs(fact, "src/a.test.ts"));
        assert!(vitest_runs("vitest\ntests/**/*_spec.js", "tests/UI/Login_spec.js"));
    }
}
