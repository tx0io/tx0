use std::collections::{HashMap, HashSet};

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{BLOCK, CLASS_DEF};
use tx0_rule::{Context, Rule, Triggers};

use crate::naming::member_names;

use super::info;

/// `getUrl` and `getURL` in one class are easy to mix up: a caller who picks the wrong one
/// gets the other behaviour without any error. Compared are the methods, nested classes and
/// names assigned in the class body. Stubs are not
/// checked, since their names are those of the code they describe.
pub(crate) struct CaseOnlyNameClash(RuleInfo);

impl CaseOnlyNameClash {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-only-name-clash",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "two members of a class have names that are equal apart from upper and lower case",
        ))
    }
}

impl Default for CaseOnlyNameClash {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseOnlyNameClash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(body) = class.child(BLOCK) else { continue };
            let members = member_names(body);
            // The names seen, and the first of them for each name in lower case.
            let mut seen: HashSet<&[u8]> = HashSet::new();
            let mut first: HashMap<Vec<u8>, &[u8]> = HashMap::new();
            for name in members {
                let text = name.text();
                if !seen.insert(text) {
                    continue;
                }
                let earlier = *first.entry(text.to_ascii_lowercase()).or_insert(text);
                if earlier != text {
                    let earlier = String::from_utf8_lossy(earlier).into_owned();
                    let this = String::from_utf8_lossy(text).into_owned();
                    let range = name.text_range();
                    cx.report_span(
                        Span::new(range.start, range.end),
                        crate::symbol(class),
                        format!("`{this}` differs from the member `{earlier}` only in upper and lower case"),
                    )
                    .emit();
                }
            }
        }
    }
}
