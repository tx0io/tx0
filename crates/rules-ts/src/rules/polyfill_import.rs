use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, IMPORT_DECL, STRING};

use super::info;
use crate::syntax::string_constant;

/// Packages such as `core-js`, `@babel/polyfill`, `regenerator-runtime`, `whatwg-fetch` and
/// `es6-promise` add features that every current browser and supported Node version
/// provide. Imported in full, they add weight to every page load. Build tools can add
/// only the polyfills the configured targets need.
///
/// Reported are imports and `require` calls of these packages and of their subpaths.
pub(crate) struct PolyfillImport(RuleInfo);

impl PolyfillImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "polyfill-import",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a polyfill package is imported for features that current browsers and Node have built in",
        ))
    }
}

impl Default for PolyfillImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PolyfillImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const POLYFILLS: &[&str] = &[
            "core-js",
            "@babel/polyfill",
            "babel-polyfill",
            "regenerator-runtime",
            "whatwg-fetch",
            "es6-promise",
            "promise-polyfill",
            "object-assign",
            "array-includes",
        ];
        let text = cx.text();
        if !POLYFILLS.iter().any(|p| text.contains(p)) {
            return;
        }
        let polyfill = |source: &str| {
            POLYFILLS
                .iter()
                .any(|p| source == *p || source.strip_prefix(p).is_some_and(|r| r.starts_with('/')))
        };
        for import in cx.nodes_of(IMPORT_DECL) {
            let Some(source) = import.child_tokens().find(|t| t.kind() == STRING) else { continue };
            let value = crate::syntax::string_value(source.text()).unwrap_or_default();
            if polyfill(&value) {
                cx.report(import, format!("`{value}` adds features that current environments have built in"))
                    .emit();
            }
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if crate::syntax::callee(call).is_some_and(|c| c.text() == b"require")
                && let Some(value) = crate::syntax::arguments(call)
                    .first()
                    .and_then(|a| string_constant(*a))
                    .filter(|v| polyfill(v))
            {
                cx.report(call, format!("`{value}` adds features that current environments have built in"))
                    .emit();
            }
        }
    }
}
