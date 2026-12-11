use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::{info, testing};

/// Test frameworks call the callback of `describe` synchronously to collect its tests. An
/// async callback returns at its first `await`, and tests registered after it are lost or
/// attached to another suite. Jest rejects such callbacks.
///
/// Reported are async functions given to `describe`, `context` or `suite`. Vitest awaits
/// the callback while it collects, so a file that imports `vitest` or a package that names
/// it (in `package.json` or a `vitest.config.*` of its directory or one above) is left
/// alone.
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

/// `vitest` when the text of the project files names Vitest, else nothing, so that the
/// directories above are asked.
fn runner(content: &str) -> String {
    let named = ["\"vitest\"", "\"vitest ", "\"vitest/", "'vitest'", "'vitest/"];
    if named.iter().any(|n| content.contains(n)) { VITEST.to_owned() } else { String::new() }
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
        if cx.project() == Some(VITEST)
            || crate::syntax::imports_module(cx, |spec| spec == "vitest" || spec.starts_with("vitest/"))
        {
            return;
        }
        for found in testing::test_calls(cx) {
            if found.role != testing::Role::Suite {
                continue;
            }
            let Some(callback) = found.callback().filter(|f| crate::syntax::is_async_function(*f)) else {
                continue;
            };
            let Some(keyword) = callback.child_token(tx0_ts::kind::ASYNC_KW) else { continue };
            cx.report_span(
                crate::syntax::token_span(keyword),
                crate::symbol(found.call),
                "this suite callback is async, but suites are collected synchronously",
            )
            .emit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::runner;

    #[test]
    fn project_files_that_name_vitest() {
        assert_eq!(runner(r#"{"devDependencies": {"vitest": "^3.0.0"}}"#), "vitest");
        assert_eq!(runner(r#"{"scripts": {"test": "vitest run"}}"#), "vitest");
        assert_eq!(runner("import { defineConfig } from 'vitest/config';"), "vitest");
        assert_eq!(runner(r#"{"devDependencies": {"jest": "^29.0.0"}}"#), "");
        assert_eq!(runner(r#"{"devDependencies": {"vitest-mock-extended": "^2.0.0"}}"#), "");
    }
}
