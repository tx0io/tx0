//! The rules of the Go pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod defer_in_loop;
mod identical_operands;
mod lost_cancel;
mod printf;
mod self_assignment;
mod unreachable_code;
mod waitgroup_add_in_goroutine;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(unreachable_code::UnreachableCode::new()),
        Box::new(printf::Printf::new()),
        Box::new(waitgroup_add_in_goroutine::WaitGroupAddInGoroutine::new()),
        Box::new(lost_cancel::LostCancel::new()),
        Box::new(defer_in_loop::DeferInLoop::new()),
    ]
}

/// Metadata of a rule in the `tx0/go` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/go:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
    }
}
