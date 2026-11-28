use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{EXTENDS_CLAUSE, HERITAGE_TYPE, INTERFACE_DECL, NAME, OBJECT_TYPE};

use super::info;
use crate::syntax::{contains_comment, recovered};

/// `interface Props {}` or `interface Options extends Base {}`: an interface without
/// members accepts every value that is not `null` or `undefined`, or is the same as the one
/// type it extends. A type alias says the second plainly, and the first is rarely meant.
///
/// Interfaces that extend two or more types combine them and are left alone, and so are
/// interfaces with a comment inside, which merge with declarations elsewhere on purpose.
pub(crate) struct EmptyInterface(RuleInfo);

impl EmptyInterface {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-interface",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an interface declares no members of its own",
        ))
    }
}

impl Default for EmptyInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyInterface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INTERFACE_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(INTERFACE_DECL) {
            let Some(body) = decl.child(OBJECT_TYPE) else { continue };
            let bases = decl
                .child(EXTENDS_CLAUSE)
                .map_or(0, |e| e.children().filter(|h| h.kind() == HERITAGE_TYPE).count());
            if body.children().next().is_some() || bases > 1 || contains_comment(body) || recovered(decl) {
                continue;
            }
            let anchor = decl.child(NAME).unwrap_or(decl);
            cx.report(anchor, "this interface declares no members").emit();
        }
    }
}
