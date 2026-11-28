use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, RETURN_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{enclosing_body, name_text};

/// Many exits make it hard to see what a method guarantees when it ends, and easy to skip a
/// step on one of the paths. Returns in lambdas and local functions are not counted. The
/// maximum is the parameter `max_returns`, 5 by default.
pub(crate) struct ManyReturns(RuleInfo);

impl ManyReturns {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "many-returns",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a method has more `return` statements than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_returns".to_owned(),
            default: ParamValue::Integer(5),
            description: "the most return statements a method may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for ManyReturns {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManyReturns {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_returns")).unwrap_or(usize::MAX);
        for decl in cx.nodes_of(METHOD_DECL) {
            let count = decl
                .descendants()
                .filter(|n| {
                    n.kind() == RETURN_STMT && enclosing_body(*n).is_some_and(|b| b.id() == decl.id())
                })
                .count();
            if count > max {
                let name = name_text(decl);
                cx.report(
                    decl.child(NAME).unwrap_or(decl),
                    format!("`{name}` has {count} `return` statements, more than {max}"),
                )
                .emit();
            }
        }
    }
}
