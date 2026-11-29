//! Values across calls and files.
//!
//! Each rule is a check of `tx0-deep` over the records of [`crate::deep`]: a function is
//! described once, by the issues it has when a caller passes certain values, and a
//! caller is checked against the descriptions of the functions it calls, up to three
//! calls down. Calls find their targets as the taint rules do: a
//! function of the package or an imported package by name, a method on a receiver of a
//! declared type. A call whose targets are not known is not relied on.
//!
//! - `division-by-zero-across-calls`: an integer parameter divides on every path through a
//!   function and nothing in it compares the parameter with anything, and a call passes 0.
//! - `index-out-of-bounds-across-calls`: an integer parameter indexes a slice, array or
//!   string parameter on every path through a function without being compared with
//!   anything, and a call passes `len` of the very slice it passes, or a negative
//!   constant. Each is a panic at run time.
//!
//! A result that a callee returns as 0 or -1 on some path is not enough: measured on 40
//! projects, nearly every such finding rested on a format, a range or an earlier call that
//! the callee's description cannot see.

use tx0_config::{Level, Tier};
use tx0_deep::{DeepRule, EventKind};
use tx0_rule::Rule;

use super::info;
use crate::taint::GoResolve;

static RESOLVE: GoResolve = GoResolve;

fn rule(name: &str, tags: &[&str], summary: &str, kind: EventKind) -> Box<dyn Rule> {
    // Values followed through calls into other functions and files: the deepest analysis.
    let info = info(name, Tier::All, Level::Warning, tags, summary).at_depth(tx0_config::Depth::Deep);
    Box::new(DeepRule::new(info, kind, &RESOLVE))
}

pub(super) fn rules() -> Vec<Box<dyn Rule>> {
    vec![
        rule(
            "division-by-zero-across-calls",
            &["bug", "cwe-369"],
            "an integer divisor is zero through a call: 0 passed to a parameter that divides on every path",
            EventKind::DivZero,
        ),
        rule(
            "index-out-of-bounds-across-calls",
            &["bug", "cwe-129"],
            "an index is out of range through a call: the length or a negative number passed to a parameter that indexes on every path",
            EventKind::OutOfBounds,
        ),
    ]
}
