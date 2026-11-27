use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{JSX_ELEMENT, JSX_FRAGMENT, JSX_SELF_CLOSING_ELEMENT};

use super::info;
use crate::scope::{Access, BindingKind, Scopes};
use crate::syntax::{token_span, token_str};

/// `import { debounce } from "lodash"` with `debounce` never used: an import that nothing
/// refers to still loads its module, slows down builds and tests, and misleads readers
/// about what the file depends on. It is often left over from code that was removed.
///
/// A name counts as used when anything refers to it, as a value or as a type, including
/// export lists and `typeof` queries in types. `React` is left alone in files with JSX, which the classic JSX transform
/// compiles to calls of `React.createElement`. Files with syntax errors or a `with`
/// statement are skipped.
pub(crate) struct UnusedImport(RuleInfo);

impl UnusedImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-import",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an imported name is never used in the file",
        ))
    }
}

impl Default for UnusedImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.tree().errors().is_empty() || cx.text().contains("with (") || cx.text().contains("with(") {
            return;
        }
        let jsx = [JSX_ELEMENT, JSX_SELF_CLOSING_ELEMENT, JSX_FRAGMENT]
            .iter()
            .any(|k| cx.nodes_of(*k).next().is_some());
        let scopes = Scopes::of(cx);
        let queried = crate::syntax::type_query_names(cx);
        let mut unused = Vec::new();
        for var in scopes.variables() {
            let mut bindings = scopes.bindings(var);
            let (Some(binding), None) = (bindings.next(), bindings.next()) else { continue };
            if !matches!(binding.kind, BindingKind::Import | BindingKind::TypeImport) {
                continue;
            }
            let name = token_str(binding.name);
            if jsx && name == "React" {
                continue;
            }
            if scopes.references(var).any(|r| r.access != Access::Declaration)
                || queried.binary_search(&binding.name.text()).is_ok()
            {
                continue;
            }
            unused.push((binding.name, binding.node));
        }
        for (name, node) in unused {
            cx.report_span(
                token_span(name),
                crate::symbol(node),
                format!("`{}` is imported but never used", token_str(name)),
            )
            .emit();
        }
    }
}
