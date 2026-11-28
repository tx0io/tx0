use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{ARG_LIST, CLASS_DEF};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;

/// `class Point(object):`: every class derives from `object` in Python 3, so naming it is
/// a leftover from Python 2, where it made a new-style class.
///
/// The fix removes the base list, or only `object` from it, and is safe.
pub(crate) struct ObjectBaseClass(RuleInfo);

impl ObjectBaseClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "object-base-class",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class names `object` as its base, which every class already has",
        ))
    }
}

impl Default for ObjectBaseClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObjectBaseClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(bases) = class.child(ARG_LIST) else { continue };
            let items: Vec<_> = bases.children().collect();
            let [only] = items.as_slice() else { continue };
            if only.text() != b"object" {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.builtin(*only) != Some("object") {
                continue;
            }
            let range = bases.text_range();
            cx.report(*only, "every class derives from `object`, so naming it as the base changes nothing")
                .fix(
                    Applicability::Safe,
                    "remove the base list",
                    vec![Edit { span: Span::new(range.start, range.end), replacement: String::new() }],
                )
                .emit();
        }
    }
}
