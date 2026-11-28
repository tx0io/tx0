use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, spreads, unparen};

/// `slog.Info("saved", "path", p, "size")`: after the message, the logging functions of
/// `log/slog` take keys and values in turns, so a key without a value is logged under the
/// key `!BADKEY` and the record no longer says what it was meant to.
///
/// Checked are `Debug`, `Info`, `Warn`, `Error`, their `Context` forms and `Log` of
/// `log/slog`, resolved through the imports. The arguments after the message are read in
/// order: a call of one of the attribute functions of `log/slog`, such as `slog.String`,
/// stands alone, and a constant string is a key that needs a value after it. The check
/// stops at the first argument that is neither, since it may be an attribute held in a
/// variable, and skips calls that pass `args...`.
pub(crate) struct SlogUnpairedArgument(RuleInfo);

impl SlogUnpairedArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "slog-unpaired-argument",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a structured log call is given a key without a value",
        ))
    }
}

impl Default for SlogUnpairedArgument {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions with the number of arguments up to and including the message.
const FUNCTIONS: [(&[u8], usize); 9] = [
    (b"Debug", 1),
    (b"Info", 1),
    (b"Warn", 1),
    (b"Error", 1),
    (b"DebugContext", 2),
    (b"InfoContext", 2),
    (b"WarnContext", 2),
    (b"ErrorContext", 2),
    (b"Log", 3),
];

const ATTRIBUTES: [&[u8]; 11] = [
    b"String",
    b"Int",
    b"Int64",
    b"Uint64",
    b"Float64",
    b"Bool",
    b"Time",
    b"Duration",
    b"Any",
    b"Group",
    b"Attr",
];

impl Rule for SlogUnpairedArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["log/slog"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"log/slog") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"log/slog", function)) = called(&scopes, call) else { continue };
            let Some(&(_, skip)) = FUNCTIONS.iter().find(|(f, _)| *f == function) else { continue };
            if spreads(call) {
                continue;
            }
            let args = arguments(call);
            let mut rest = args.iter().skip(skip).map(|a| unparen(*a));
            while let Some(arg) = rest.next() {
                if matches!(called(&scopes, arg), Some((b"log/slog", attribute)) if ATTRIBUTES.contains(&attribute))
                {
                    continue;
                }
                let Some(key) = scopes.constant_string(arg) else { break };
                if rest.next().is_none() {
                    let key = String::from_utf8_lossy(&key).into_owned();
                    cx.report(arg, format!("the key `{key}` has no value after it"))
                        .note("slog logs it under `!BADKEY`; give it a value or remove it")
                        .emit();
                }
            }
        }
    }
}
