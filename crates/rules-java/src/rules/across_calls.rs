//! Values across calls and files.
//!
//! Each rule is a check of `tx0-deep` over the records of [`crate::deep`]: a method is
//! described once, by the issues it has when a caller passes certain values and by the
//! literals it returns, and a caller is checked against the descriptions of the methods it
//! calls, up to three calls down. Calls find their targets as the taint rules do: a method
//! of the class, its outer classes and supertypes, or of the declared type of the receiver
//! and its subtypes. A call whose targets are not known is not relied on.
//!
//! - `division-by-zero-across-calls`: an integer parameter divides on every path through a
//!   method and nothing in it compares the parameter with anything, and a call passes 0;
//!   or a method with an integer result returns the literal 0 on some path and its result
//!   divides without being compared with anything. Each throws `ArithmeticException`.
//! - `index-out-of-bounds-across-calls`: an integer parameter indexes an array parameter
//!   on every path through a method without being compared with anything, and a call
//!   passes the `length` of the very array it passes, or a negative constant; or a method
//!   returns the literal -1 on some path and its result indexes an array, or is an index
//!   argument of `substring`, `charAt` or `subList`, without being compared with anything.
//!   Each throws an `IndexOutOfBoundsException`.

use tx0_config::{Level, Tier};
use tx0_deep::{DeepRule, EventKind};
use tx0_rule::Rule;

use super::info;
use crate::taint::JavaResolve;

static RESOLVE: JavaResolve = JavaResolve;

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
