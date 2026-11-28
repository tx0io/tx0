use tx0_cpp::kind::{ARG_LIST, CALL_EXPR, DECLARATION, INIT_DECLARATOR, INITIALIZER_LIST};

use crate::cxx::{NamedCall, std_name, std_type};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A seed from `time()` takes one of a few values per second; anyone who knows roughly when
/// the program started can reproduce its random numbers. `std::random_device` gives an
/// unpredictable seed.
pub(crate) struct RandomSeededWithTime(RuleInfo);

impl RandomSeededWithTime {
    pub(crate) fn new() -> Self {
        Self(info(
            "random-seeded-with-time",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-337"],
            "a random generator is seeded with the current time, which anyone can guess",
        ))
    }
}

impl Default for RandomSeededWithTime {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RandomSeededWithTime {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("time") {
            return;
        }
        let timed = |n: tx0_syntax::SyntaxNode<'_>| {
            let n = unparen(n);
            std::iter::once(n).chain(n.descendants()).any(|d| {
                NamedCall::of(d).is_some_and(|c| {
                    c.call.kind() == CALL_EXPR
                        && (c.callee.text() == b"time" || std_name(cx, c.callee, &["time"]).is_some())
                })
            })
        };
        let mut seeds = Vec::new();
        for call in crate::facts::Calls::named(cx, &[b"srand"]) {
            if let Some(args) = call.arguments() {
                seeds.extend(args);
            }
        }
        for declaration in cx.nodes_of(DECLARATION) {
            let engines = [
                "mt19937",
                "mt19937_64",
                "default_random_engine",
                "minstd_rand",
                "minstd_rand0",
                "ranlux24",
                "ranlux48",
            ];
            if std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &engines).is_none() {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                if let Some(list) =
                    init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST)
                {
                    seeds.extend(list.children());
                }
            }
        }
        let seeds: Vec<_> = seeds.into_iter().filter(|s| timed(*s)).collect();
        for seed in seeds {
            cx.report(seed, "the generator is seeded with the time, which is easy to guess")
                .note("seed from `std::random_device`")
                .emit();
        }
    }
}
