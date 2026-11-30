use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant};

/// `FastAPI(debug=True)`: in debug mode `FastAPI` and `Starlette` answer an unhandled error
/// with the traceback, including source lines and local values, as the body of the
/// response. On a server others can reach, that shows them the inner workings of the
/// program and often secrets in its variables (CWE-489, CWE-209).
///
/// Reported are `fastapi.FastAPI(...)` and `starlette.applications.Starlette(...)` with
/// `debug=True` written as a literal. A value read from the configuration is left alone,
/// and so are test files, whose applications show tracebacks to the test on purpose.
pub(crate) struct FastapiDebug(RuleInfo);

impl FastapiDebug {
    pub(crate) fn new() -> Self {
        Self(info(
            "fastapi-debug",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-489", "cwe-209"],
            "a FastAPI or Starlette application is created in debug mode, which sends tracebacks to clients",
        ))
    }
}

impl Default for FastapiDebug {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FastapiDebug {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("debug") || cx.in_test_file() {
            return;
        }
        let mut scopes = None;
        let names = ["fastapi.FastAPI", "fastapi.applications.FastAPI", "starlette.applications.Starlette"];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            let Some(debug) = args.keyword("debug") else { continue };
            if keyword_constant(debug) != Some(Keyword::True) {
                continue;
            }
            let short = name.rsplit('.').next().unwrap_or(&name);
            cx.report(
                debug,
                format!("this `{short}` application sends the traceback of every error to the client"),
            )
            .note("leave `debug` off outside development, or read it from the environment")
            .emit();
        }
    }
}
