//! What the tests of every Go rule share.

use tx0_go_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants};

fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/go:{name}")).expect("rule exists")
}

pub(crate) fn example(name: &str, text: &str) {
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    check_variants(&pack, rule.as_ref(), text, VARIANTS);
}

/// Changes that keep the meaning of Go code and must keep every finding and its identity.
const VARIANTS: &[Variant] = &[
    ("declarations before", |t| t.replacen("\nfunc ", "\nvar unrelated = 1\n\nfunc ", 1)),
    ("spaces around operators", |t| {
        t.replace(" = ", "  =  ").replace(" && ", "  &&  ").replace(" - ", "  -  ")
    }),
    ("comment lines", |t| t.replace("\n\t", "\n\t// note\n\t")),
    ("blank lines", |t| t.replace("\n\t", "\n\n\t")),
];
