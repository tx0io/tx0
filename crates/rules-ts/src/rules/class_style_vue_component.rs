use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{IMPORT_DECL, STRING};

use super::info;

/// The class component libraries are deprecated and not maintained for Vue 3. Components
/// written with them need to be rewritten before an upgrade; `defineComponent` and the
/// composition API give the same type support.
///
/// Reported are imports of `vue-class-component` and `vue-property-decorator`.
pub(crate) struct ClassStyleVueComponent(RuleInfo);

impl ClassStyleVueComponent {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-style-vue-component",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class decorator package made for Vue 2 is imported",
        ))
    }
}

impl Default for ClassStyleVueComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassStyleVueComponent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("vue-class-component") && !cx.text().contains("vue-property-decorator") {
            return;
        }
        for import in cx.nodes_of(IMPORT_DECL) {
            let Some(source) = import.child_tokens().find(|t| t.kind() == STRING) else { continue };
            let value = crate::syntax::string_value(source.text()).unwrap_or_default();
            if value == "vue-class-component" || value == "vue-property-decorator" {
                cx.report(import, format!("`{value}` is deprecated and not maintained for Vue 3")).emit();
            }
        }
    }
}
