use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, ATTRIBUTE_EXPR, CLASS_DEF, KEYWORD_ARG, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{one_line, same_tokens};

/// `class Admin(User, User):`: a class cannot list the same base twice, and Python raises
/// `TypeError: duplicate base class` when the class statement runs.
pub(crate) struct DuplicateBaseClass(RuleInfo);

impl DuplicateBaseClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-base-class",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a class lists the same base twice",
        ))
    }
}

impl Default for DuplicateBaseClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateBaseClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(bases) = class.child(ARG_LIST) else { continue };
            let bases: Vec<_> = bases
                .children()
                .filter(|b| b.kind() != KEYWORD_ARG && (b.kind() == NAME || b.kind() == ATTRIBUTE_EXPR))
                .collect();
            for (at, base) in bases.iter().enumerate() {
                if bases[..at].iter().any(|earlier| same_tokens(*earlier, *base)) {
                    let shown = one_line(cx, *base);
                    cx.report(
                        *base,
                        format!(
                            "`{shown}` is already a base of this class, so defining it raises `TypeError`"
                        ),
                    )
                    .emit();
                }
            }
        }
    }
}
