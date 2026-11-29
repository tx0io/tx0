//! The rules of the Dockerfile pack, grouped by family: base images, users and
//! permissions, what RUN instructions fetch and install, and mistakes that make an
//! instruction do nothing or fail.
//!
//! The concepts follow the Dockerfile reference and Docker's guide to writing Dockerfiles,
//! the manuals of apt, apk, dnf and pip, and CWE for the security rules.

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod build;
mod images;
mod packages;
mod security;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = Vec::new();
    rules.extend(images::all());
    rules.extend(security::all());
    rules.extend(packages::all());
    rules.extend(build::all());
    rules
}

fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/dockerfile:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    }
}

/// Declares a rule struct whose check is a function of the context.
macro_rules! rule {
    ($name:ident, $id:literal, $tier:expr, $level:expr, $tags:expr, $summary:literal, $check:expr) => {
        pub(crate) struct $name(tx0_config::RuleInfo);

        impl $name {
            pub(crate) fn new() -> Self {
                Self(super::info($id, $tier, $level, $tags, $summary))
            }
        }

        impl tx0_rule::Rule for $name {
            fn info(&self) -> &tx0_config::RuleInfo {
                &self.0
            }

            fn check(&self, cx: &mut tx0_rule::Context<'_>) {
                // Test inputs are not deployed, and are often wrong on purpose.
                if cx.in_test_file() {
                    return;
                }
                let check: fn(&mut tx0_rule::Context<'_>) = $check;
                check(cx);
            }
        }
    };
}
pub(crate) use rule;
