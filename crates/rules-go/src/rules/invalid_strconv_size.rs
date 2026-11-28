use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, int_value};

/// `strconv.ParseInt(s, 10, 128)`: the bit size of the parsing functions of `strconv` says
/// which Go type the result must fit, and the base must be 0 or between 2 and 36.
/// `ParseInt` and `ParseUint` return an error for a bit size above 64 or another base,
/// whatever the input, and `FormatInt`, `FormatUint`, `AppendInt` and `AppendUint` panic
/// for a base outside 2 to 36. `ParseFloat` knows the bit sizes 32 and 64 and
/// `ParseComplex` 64 and 128; they take any other as the larger one.
///
/// Checked are integer literals given as the base or bit size of these functions of
/// `strconv`, resolved through the imports.
pub(crate) struct InvalidStrconvSize(RuleInfo);

impl InvalidStrconvSize {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-strconv-size",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `strconv` function is given a base or bit size it does not accept",
        ))
    }
}

impl Default for InvalidStrconvSize {
    fn default() -> Self {
        Self::new()
    }
}

/// Which argument is checked, and how.
enum Check {
    ParseBase,
    FormatBase,
    /// A bit size above 64 makes the call fail.
    IntBits,
    /// Any bit size but the two given is taken as the second.
    Bits(u64, u64),
}

/// A function with its checked arguments by position.
type Checked = (&'static [u8], &'static [(usize, Check)]);

const FUNCTIONS: [Checked; 8] = [
    (b"ParseInt", &[(1, Check::ParseBase), (2, Check::IntBits)]),
    (b"ParseUint", &[(1, Check::ParseBase), (2, Check::IntBits)]),
    (b"ParseFloat", &[(1, Check::Bits(32, 64))]),
    (b"ParseComplex", &[(1, Check::Bits(64, 128))]),
    (b"FormatInt", &[(1, Check::FormatBase)]),
    (b"FormatUint", &[(1, Check::FormatBase)]),
    (b"AppendInt", &[(2, Check::FormatBase)]),
    (b"AppendUint", &[(2, Check::FormatBase)]),
];

impl Rule for InvalidStrconvSize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["strconv"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"strconv") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"strconv", function)) = called(&scopes, call) else { continue };
            let Some((_, checks)) = FUNCTIONS.iter().find(|(f, _)| *f == function) else { continue };
            let args = arguments(call);
            for (at, check) in *checks {
                let Some(arg) = args.get(*at).copied() else { continue };
                let Some(value) = int_value(arg) else { continue };
                let name = String::from_utf8_lossy(function);
                let message = match check {
                    Check::ParseBase if value == 1 || value > 36 => {
                        format!("`strconv.{name}` does not accept the base {value}, so it always fails")
                    }
                    Check::FormatBase if !(2..=36).contains(&value) => {
                        format!("`strconv.{name}` panics for the base {value}")
                    }
                    Check::IntBits if value > 64 => {
                        format!("`strconv.{name}` does not accept the bit size {value}, so it always fails")
                    }
                    Check::Bits(small, large) if value != *small && value != *large => {
                        format!("`strconv.{name}` has no bit size {value} and takes it as {large}")
                    }
                    _ => continue,
                };
                cx.report(arg, message).emit();
            }
        }
    }
}
