use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A view model that exposes `val state = MutableStateFlow(...)` lets every observer write to
/// its state. The usual shape is a private mutable property and a public read-only view,
/// such as `val state: StateFlow<T> = _state.asStateFlow()`.
pub(crate) struct ExposedMutableState(RuleInfo);

impl ExposedMutableState {
    pub(crate) fn new() -> Self {
        Self(info(
            "exposed-mutable-state-holder",
            Tier::Recommended,
            Level::Warning,
            &["smell", "concurrency"],
            "a public property holds a `MutableStateFlow`, `MutableSharedFlow` or `MutableLiveData`, so any caller can change the state",
        ))
    }
}

impl Default for ExposedMutableState {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExposedMutableState {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if is_local(decl) || enclosing_class(decl).is_none() {
                continue;
            }
            if has_modifier(decl, PRIVATE_KW)
                || has_modifier(decl, PROTECTED_KW)
                || has_modifier(decl, INTERNAL_KW)
                || has_modifier(decl, OVERRIDE_KW)
            {
                continue;
            }
            let declared = declared_type(decl).and_then(type_name);
            let created = initializer(decl).map(unparen).and_then(Call::of).and_then(Call::name);
            let holder = [declared, created]
                .into_iter()
                .flatten()
                .find(|n| matches!(*n, "MutableStateFlow" | "MutableSharedFlow" | "MutableLiveData"));
            let Some(holder) = holder else { continue };
            let at = decl.child(NAME).unwrap_or(decl);
            cx.report(at, format!("the public `{}` is a `{holder}` that any caller can write", text(at)))
                .note("keep the mutable holder private and expose a read-only view")
                .emit();
        }
    }
}
