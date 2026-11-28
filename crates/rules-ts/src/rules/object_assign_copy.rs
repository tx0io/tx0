use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{OBJECT_EXPR, SPREAD_ELEMENT};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `Object.assign({}, defaults, options)` copies objects into a fresh one, which the object
/// spread `{ ...defaults, ...options }` writes as a literal, with types that TypeScript
/// follows more precisely.
///
/// Reported are calls of the global `Object.assign` whose first argument is an object
/// literal and which have no spread arguments. The fix writes the spread; it is unsafe,
/// since `assign` runs setters, and `__proto__` in a source sets the prototype where a
/// spread copies an ordinary property.
pub(crate) struct ObjectAssignCopy(RuleInfo);

impl ObjectAssignCopy {
    pub(crate) fn new() -> Self {
        Self(info(
            "object-assign-copy",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`Object.assign` copies into an object literal where a spread would",
        ))
    }
}

impl Default for ObjectAssignCopy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObjectAssignCopy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["assign"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["assign"]) {
            let Some(object) = calls::receiver(call) else { continue };
            if scopes.global(object) != Some("Object") {
                continue;
            }
            let args = calls::args(call);
            let Some(target) = args.first().map(|a| unparen(*a)).filter(|a| a.kind() == OBJECT_EXPR) else {
                continue;
            };
            if args.len() < 2 || args.iter().any(|a| a.kind() == SPREAD_ELEMENT) {
                continue;
            }
            let mut parts: Vec<String> = target.children().map(|m| cx.text_of(m).to_owned()).collect();
            parts.extend(args[1..].iter().map(|a| format!("...{}", cx.text_of(*a))));
            let replacement = format!("{{ {} }}", parts.join(", "));
            cx.report(call, "`Object.assign` copies into a fresh object; write an object spread")
                .fix(Applicability::Unsafe, "write an object spread", vec![replace(call, replacement)])
                .emit();
        }
    }
}
