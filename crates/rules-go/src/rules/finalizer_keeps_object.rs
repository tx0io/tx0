use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, FUNC_LIT, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes, Target};
use crate::syntax::{arguments, called, unparen};

/// `runtime.SetFinalizer(f, func(*File) { f.Close() })`: the function literal captures
/// `f`, and the finalizer is reachable from `f`, so `f` stays reachable forever and the
/// finalizer never runs. The finalizer works on its argument instead.
///
/// Reported is a call of `runtime.SetFinalizer` whose finalizer is a function literal
/// that mentions the variable given as the object.
pub(crate) struct FinalizerKeepsObject(RuleInfo);

impl FinalizerKeepsObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "finalizer-keeps-object",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a finalizer captures its own object, which then is never collected",
        ))
    }
}

impl Default for FinalizerKeepsObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalizerKeepsObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"runtime") || !cx.text().contains("SetFinalizer(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"runtime", b"SetFinalizer")) {
                continue;
            }
            let [object, finalizer] = arguments(call)[..] else { continue };
            let (object, finalizer) = (unparen(object), unparen(finalizer));
            if object.kind() != NAME || finalizer.kind() != FUNC_LIT {
                continue;
            }
            let Target::Decl(decl) = scopes.resolve(object) else { continue };
            let captured = finalizer
                .descendants()
                .filter(|n| n.kind() == NAME)
                .find(|n| matches!(scopes.resolve(*n), Target::Decl(d) if d.name == decl.name));
            if let Some(use_) = captured {
                cx.report(
                    use_,
                    format!("the finalizer keeps `{}` reachable, so it never runs", cx.text_of(object)),
                )
                .note("use the finalizer's argument instead")
                .emit();
            }
        }
    }
}
