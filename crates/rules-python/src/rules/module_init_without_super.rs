use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, BLOCK, CALL_EXPR, FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule};

use crate::api::classes_based_on;
use crate::defs::{name, own_nodes};
use crate::metrics::name_span;

use super::info;

/// `torch.nn.Module.__init__` sets up the registries of parameters, buffers and submodules;
/// until it has run, assigning a layer to `self` raises `AttributeError` and the module is
/// unusable. Every `__init__` of a subclass calls `super().__init__()` first.
pub(crate) struct ModuleInitWithoutSuper(RuleInfo);

impl ModuleInitWithoutSuper {
    pub(crate) fn new() -> Self {
        Self(info(
            "module-init-without-super",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `torch.nn.Module` subclass defines `__init__` without calling the base initializer",
        ))
    }
}

impl Default for ModuleInitWithoutSuper {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ModuleInitWithoutSuper {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("Module") {
            return;
        }
        let mut scopes = None;
        for class in classes_based_on(cx, &mut scopes, &["torch.nn.Module", "torch.nn.modules.module.Module"])
        {
            let Some(body) = class.child(BLOCK) else { continue };
            let Some(init) =
                body.children().find(|c| c.kind() == FUNCTION_DEF && name(*c) == Some(b"__init__"))
            else {
                continue;
            };
            let calls_base = own_nodes(init).any(|n| {
                n.kind() == CALL_EXPR
                    && n.first_child().is_some_and(|c| {
                        c.kind() == ATTRIBUTE_EXPR
                            && c.child_token(IDENT).is_some_and(|t| t.text() == b"__init__")
                    })
            });
            if !calls_base {
                cx.report_span(
                    name_span(init),
                    crate::symbol(init),
                    "this `__init__` never calls `super().__init__()`",
                )
                .emit();
            }
        }
    }
}
