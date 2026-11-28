use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Drawing and layout callbacks run many times a second during animations. Creating
/// `Paint`, `Rect`, `Path` and similar objects there makes garbage on every frame and causes
/// collection pauses. The Android performance guidance creates them once, as properties.
pub(crate) struct DrawAllocation(RuleInfo);

impl DrawAllocation {
    pub(crate) fn new() -> Self {
        Self(info(
            "allocation-in-draw",
            Tier::Recommended,
            Level::Warning,
            &["performance", "android"],
            "an object such as a `Paint` or `Rect` is created in `onDraw`, `onMeasure` or `onLayout`, which run for every frame",
        ))
    }
}

impl Default for DrawAllocation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DrawAllocation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !has_modifier(decl, OVERRIDE_KW)
                || !matches!(name_of(decl), Some("onDraw" | "onMeasure" | "onLayout" | "dispatchDraw"))
            {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            for node in body.descendants() {
                let Some(call) = Call::of(node) else { continue };
                let Some(name) = call.name() else { continue };
                let drawing = matches!(
                    name,
                    "Paint"
                        | "Rect"
                        | "RectF"
                        | "Path"
                        | "Matrix"
                        | "LinearGradient"
                        | "RadialGradient"
                        | "Region"
                        | "Canvas"
                );
                if !drawing || call.callee.kind() != NAME_REF {
                    continue;
                }
                cx.report(node, format!("a new `{name}` is created on every frame"))
                    .note("create it once and reuse it")
                    .emit();
            }
        }
    }
}
