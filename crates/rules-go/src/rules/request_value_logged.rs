use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::request::{Arg, sinks};

/// `log.Printf("login failed for %s", r.FormValue("user"))`: a value with a line break
/// writes lines of its own into the log, which can forge entries or hide an attack from
/// whoever reads the log. Structured logging with `log/slog` quotes values; text logs
/// quote them with `%q`.
///
/// A request value of the handler, as described for the request values of the pack, must
/// be an argument of `Print`, `Printf`, `Println`, `Fatal`, `Fatalf`, `Panicf` of `log`.
/// Many logs are read only by programs that split on records rather than lines, so the
/// rule is strict.
pub(crate) struct RequestValueLogged(RuleInfo);

impl RequestValueLogged {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-value-logged",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-117"],
            "a value taken from an HTTP request is written to a text log as it is",
        ))
    }
}

impl Default for RequestValueLogged {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: [(&[u8], &[u8], Arg); 6] = [
    (b"log", b"Print", Arg::From(0)),
    (b"log", b"Printf", Arg::From(1)),
    (b"log", b"Println", Arg::From(0)),
    (b"log", b"Fatal", Arg::From(0)),
    (b"log", b"Fatalf", Arg::From(1)),
    (b"log", b"Panicf", Arg::From(1)),
];

impl Rule for RequestValueLogged {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (arg, function) in sinks(cx, &FUNCTIONS) {
            cx.report(arg, format!("`{function}` writes a value taken from the request as it is"))
                .note("a line break in it forges log lines; quote it with `%q` or use `log/slog`")
                .emit();
        }
    }
}
