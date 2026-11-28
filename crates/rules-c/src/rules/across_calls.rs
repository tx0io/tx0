//! Memory and values across calls and files.
//!
//! Each rule is a check of `tx0-deep` over the records of [`crate::deep`]: a function is
//! described once, by what it does to its parameters and its result on every path that
//! returns, and a caller is checked against the descriptions of the functions it calls, up
//! to three calls down, in the same file or another. A call reaches a function by name;
//! one that resolves to nothing, to a function pointer, or to several functions that do
//! not all agree, is not relied on.
//!
//! - `use-after-free-across-calls`: a pointer is dereferenced, or given to a function of
//!   the C library that reads what it points to, after a function of the project freed it.
//!   A function frees its parameter when it calls `free` on it, or hands it to a function
//!   that frees it, on every path that returns; `if (p) free(p);` counts.
//! - `double-free-across-calls`: memory a function of the project freed is freed again,
//!   with `free` or by another function that frees it; or memory freed with `free` is
//!   handed to a function that frees it.
//! - `leak-across-calls`: a function of the project returned a new allocation, and the
//!   caller returns without freeing it, storing it or passing it on. A function returns a
//!   new allocation when every path returns either null or memory it allocated (or got
//!   from such a function) and did not store or pass anywhere. `main` is left alone.
//! - `division-by-zero-across-calls`: an integer parameter divides on every path through a
//!   function and nothing in it compares the parameter with anything, and a call passes 0;
//!   or a function returns the literal 0 on some path and its result divides without being
//!   compared with anything.
//! - `index-out-of-bounds-across-calls`: an integer parameter indexes memory on every path
//!   through a function without being compared with anything, and a call passes a
//!   negative constant; or a function returns the literal -1 on some path and its result
//!   indexes without being compared with anything.

use tx0_config::{Level, Tier};
use tx0_deep::{DeepRule, EventKind};
use tx0_rule::Rule;

use super::info;
use crate::deep::CResolve;

static RESOLVE: CResolve = CResolve;

fn rule(name: &str, cwe: &str, summary: &str, kind: EventKind) -> Box<dyn Rule> {
    let info = info(name, Tier::All, Level::Warning, &["bug", cwe], summary);
    Box::new(DeepRule::new(info, kind, &RESOLVE).same_file_first())
}

pub(super) fn rules() -> Vec<Box<dyn Rule>> {
    vec![
        rule(
            "use-after-free-across-calls",
            "cwe-416",
            "memory is used after a function the code calls freed it",
            EventKind::UseAfterFree,
        ),
        rule(
            "double-free-across-calls",
            "cwe-415",
            "memory is freed again after a function the code calls freed it, or the other way round",
            EventKind::DoubleFree,
        ),
        rule(
            "leak-across-calls",
            "cwe-401",
            "a new allocation returned by a function the code calls is lost when the caller returns",
            EventKind::Leak,
        ),
        rule(
            "division-by-zero-across-calls",
            "cwe-369",
            "a divisor is zero through a call: 0 passed to a parameter that divides, or a result that can be 0",
            EventKind::DivZero,
        ),
        rule(
            "index-out-of-bounds-across-calls",
            "cwe-129",
            "an index is out of bounds through a call: a negative number passed to a parameter that indexes, or a result that can be -1",
            EventKind::OutOfBounds,
        ),
    ]
}
