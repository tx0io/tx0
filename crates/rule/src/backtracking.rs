//! The reports of the three rules on regular expressions that backtrack super-linearly,
//! which every pack with such patterns has: exponential time, polynomial time, and either
//! on request input.

use tx0_regex::redos::{Growth, Slow};
use tx0_syntax::NodeId;

use crate::Context;

/// A slow pattern of the file: where to report it, and the request input it is matched
/// against, if any.
#[derive(Debug)]
pub struct Found {
    pub node: NodeId,
    pub slow: Slow,
    pub input: Option<NodeId>,
}

/// Which of the three rules reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Exponential time, not on request input.
    Exponential,
    /// Polynomial time, not on request input.
    Polynomial,
    /// Either, matched against request input.
    OnInput,
}

/// Reports the patterns of `found` that the rule of `kind` is about.
pub fn report(cx: &mut Context<'_>, found: &[Found], kind: Kind) {
    let wanted = |f: &&Found| match kind {
        Kind::Exponential => f.input.is_none() && f.slow.growth == Growth::Exponential,
        Kind::Polynomial => f.input.is_none() && f.slow.growth != Growth::Exponential,
        Kind::OnInput => f.input.is_some(),
    };
    for f in found.iter().filter(wanted) {
        report_one(cx, f);
    }
}

fn report_one(cx: &mut Context<'_>, f: &Found) {
    let tree = cx.tree();
    let node = tree.node(f.node);
    let message = f.slow.message();
    if let Some(input) = f.input {
        let input = tree.node(input);
        let message =
            format!("{message}, and it is matched against request input from `{}`", cx.one_line(input));
        cx.report(node, message).label(input, "the input").note(f.slow.note()).emit();
    } else {
        cx.report(node, message).note(f.slow.note()).emit();
    }
}
