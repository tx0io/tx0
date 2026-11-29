use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CALL_EXPR, MEMBER_EXPR};

use super::{calls, info};
use crate::syntax::{Constant, constant, unparen};

/// `items.map(f).flat()` builds an array of arrays and then a second array from it;
/// `items.flatMap(f)` does both in one pass and says so.
///
/// Reported are calls of `.flat()` or `.flat(1)` directly on the result of a `.map` call
/// with one argument. The fix writes `flatMap`; it is unsafe, since the receiver may be an
/// object other than an array with methods of these names.
pub(crate) struct MapThenFlat(RuleInfo);

impl MapThenFlat {
    pub(crate) fn new() -> Self {
        Self(info(
            "map-then-flat",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`.map(...).flat()` maps and flattens in two passes",
        ))
    }
}

impl Default for MapThenFlat {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MapThenFlat {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["flat"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for flat in calls::named(cx, &["flat"]) {
            let args = calls::args(flat);
            let depth_one = match args.as_slice() {
                [] => true,
                [depth] => constant(*depth)
                    .is_some_and(|c| matches!(c, Constant::Number(n) if (n - 1.0).abs() < f64::EPSILON)),
                _ => false,
            };
            let Some(map) = calls::receiver(flat).map(unparen).filter(|m| m.kind() == CALL_EXPR) else {
                continue;
            };
            if !depth_one || calls::name(map) != Some(b"map") || calls::args(map).len() != 1 {
                continue;
            }
            let Some(map_callee) = calls::callee(map).filter(|c| c.kind() == MEMBER_EXPR) else { continue };
            let Some(map_name) = map_callee.last_token() else { continue };
            let name = map_name.text_range();
            let end = flat.text_range().end;
            let edits = vec![
                Edit { span: Span::new(name.start, name.end), replacement: "flatMap".to_owned() },
                Edit { span: Span::new(map.text_range().end, end), replacement: String::new() },
            ];
            cx.report(flat, "`.map(...).flat()` can be written `.flatMap(...)`")
                .fix(Applicability::Unsafe, "write `flatMap`", edits)
                .emit();
        }
    }
}
