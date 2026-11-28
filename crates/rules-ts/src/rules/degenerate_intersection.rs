use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::INTERSECTION_TYPE;

use super::info;

/// `A & any` is `any`, `A & never` is `never` and `A & unknown` is `A`. Including one of
/// them either switches off checking, makes the type impossible, or adds nothing.
///
/// Reported are intersection types with a member that is `any`, `unknown` or `never`.
pub(crate) struct DegenerateIntersection(RuleInfo);

impl DegenerateIntersection {
    pub(crate) fn new() -> Self {
        Self(info(
            "degenerate-intersection",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an intersection type includes `any`, `unknown` or `never`, which makes the other members pointless",
        ))
    }
}

impl Default for DegenerateIntersection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DegenerateIntersection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('&') {
            return;
        }
        for intersection in cx.nodes_of(INTERSECTION_TYPE) {
            for member in intersection.children() {
                let effect = match crate::syntax::simple_type_name(member) {
                    Some("any") => "makes the whole type `any`",
                    Some("never") => "makes the whole type `never`",
                    Some("unknown") => "adds nothing",
                    _ => continue,
                };
                cx.report(
                    member,
                    format!("`{}` in an intersection {effect}", String::from_utf8_lossy(member.text())),
                )
                .emit();
            }
        }
    }
}
