//! What the tests of every shell rule share.
//!
//! An example marks a line that must have a finding with a comment at its end,
//! `# want "text"`, which the shared checker reads in its form `// want "text"`. That line
//! must have exactly one finding of the rule whose message contains `text`; every other
//! line must have none.

#![allow(dead_code)]

use std::fmt::Write as _;

use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants, run};
use tx0_shell_rules::{pack_with, rules};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules()
        .into_iter()
        .find(|r| r.info().id == format!("tx0/shell:{name}"))
        .unwrap_or_else(|| panic!("no rule {name}"))
}

/// Checks a rule on an annotated example and its variants.
pub(crate) fn example(name: &str, text: &str) {
    let text = text.replace("# want \"", "# // want \"");
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), &text);
    check_variants(&pack, rule.as_ref(), &text, VARIANTS);
}

/// The messages of a rule's findings on a script.
pub(crate) fn findings(name: &str, text: &str) -> Vec<String> {
    let rule = rule(name);
    run(&pack_with(Vec::new()), rule.as_ref(), text).findings.into_iter().map(|f| f.message).collect()
}

/// Changes that keep the meaning of a script and must keep every finding and its identity.
/// Examples avoid here-documents and continued lines, which these changes would alter.
const VARIANTS: &[Variant] = &[
    ("lines before", |t| {
        if let Some(rest) = t.strip_prefix("#!") {
            let (first, rest) = rest.split_once('\n').unwrap_or((rest, ""));
            format!("#!{first}\n\n\n{rest}")
        } else {
            format!("\n\n\n{t}")
        }
    }),
    ("spaces around operators", |t| {
        t.replace(" | ", "  |  ").replace(" && ", "  &&  ").replace(" || ", "  ||  ")
    }),
    ("comment lines", |t| {
        let mut out = String::new();
        for (i, line) in t.lines().enumerate() {
            if i == 0 && line.starts_with("#!") {
                let _ = writeln!(out, "{line}");
            } else {
                let _ = writeln!(out, "# note\n{line}");
            }
        }
        out
    }),
    ("blank lines", |t| t.replace('\n', "\n\n")),
    ("indentation", |t| {
        t.lines().map(|l| if l.starts_with("#!") { format!("{l}\n") } else { format!("  {l}\n") }).collect()
    }),
];
