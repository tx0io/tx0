use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{IDENT, IMPORT_SPEC, STRING};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `import _ "net/http/pprof"` registers handlers under `/debug/pprof/` on
/// `http.DefaultServeMux`, so every server that uses the default mux exposes stack traces,
/// command lines and heap profiles, and lets callers start costly profiles. Registering the
/// handlers on a separate mux that listens only locally, or behind authentication, keeps
/// them away from users.
///
/// Imports of `net/http/pprof` with the blank name are reported. A program that serves the
/// default mux only on a local address is a deliberate use, so the rule is strict.
pub(crate) struct ProfilingEndpointImport(RuleInfo);

impl ProfilingEndpointImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "profiling-endpoint-import",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-489"],
            "`net/http/pprof` is imported for its side effect, which adds profiling endpoints to the default server",
        ))
    }
}

impl Default for ProfilingEndpointImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ProfilingEndpointImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IMPORT_SPEC])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for spec in cx.nodes_of(IMPORT_SPEC) {
            let blank = spec.child_token(IDENT).is_some_and(|t| t.text() == b"_");
            let pprof = spec.child_token(STRING).is_some_and(|s| s.text() == b"\"net/http/pprof\"");
            if blank && pprof {
                cx.report(spec, "this import adds profiling endpoints to the default HTTP server")
                    .note("register the `pprof` handlers on a separate mux that is not exposed")
                    .emit();
            }
        }
    }
}
