//! Values across calls and files.
//!
//! Each rule is a check of `tx0-deep` over the records of [`crate::deep`]: a function is
//! described once, by the issues it has when a caller passes certain values and by the
//! literals it returns, and a caller is checked against the descriptions of the functions
//! it calls, up to three calls down. Calls find their targets as the taint rules do: a
//! function of the package or an imported package by name, a method on a receiver of a
//! declared type. A call whose targets are not known is not relied on.
//!
//! - `division-by-zero-across-calls`: an integer parameter divides on every path through a
//!   function and nothing in it compares the parameter with anything, and a call passes 0;
//!   or a function with one integer result returns the literal 0 on some path and its
//!   result divides without being compared with anything.
//! - `index-out-of-bounds-across-calls`: an integer parameter indexes a slice, array or
//!   string parameter on every path through a function without being compared with
//!   anything, and a call passes `len` of the very slice it passes, or a negative
//!   constant; or a function returns the literal -1 on some path and its result indexes a
//!   slice without being compared with anything. Each is a panic at run time.

use tx0_config::{Level, Tier};
use tx0_deep::{DeepRule, EventKind};
use tx0_rule::Rule;

use super::info;
use crate::taint::GoResolve;

static RESOLVE: GoResolve = GoResolve;

fn rule(name: &str, tags: &[&str], summary: &str, kind: EventKind) -> Box<dyn Rule> {
    Box::new(DeepRule::new(info(name, Tier::All, Level::Warning, tags, summary), kind, &RESOLVE))
}

pub(super) fn rules() -> Vec<Box<dyn Rule>> {
    vec![
        rule(
            "division-by-zero-across-calls",
            &["bug", "cwe-369"],
            "an integer divisor is zero through a call: 0 passed to a parameter that divides, or a result that can be 0",
            EventKind::DivZero,
        ),
        rule(
            "index-out-of-bounds-across-calls",
            &["bug", "cwe-129"],
            "an index is out of range through a call: the length or a negative number passed to a parameter that indexes, or a result that can be -1",
            EventKind::OutOfBounds,
        ),
    ]
}
