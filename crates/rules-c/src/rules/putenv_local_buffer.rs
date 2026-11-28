use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, array_length, function_of, name_of};
use crate::scope::{DeclKind, Scopes};

/// `char buf[64]; snprintf(buf, ...); putenv(buf);`: `putenv` does not copy the string but
/// makes it part of the environment, so when the function returns the environment points
/// into stack memory that later calls overwrite. `setenv` copies.
pub(crate) struct PutenvLocalBuffer(RuleInfo);

impl PutenvLocalBuffer {
    pub(crate) fn new() -> Self {
        Self(info(
            "putenv-local-buffer",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-562"],
            "`putenv` is given a local array, which the environment keeps using after the function returns",
        ))
    }
}

impl Default for PutenvLocalBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PutenvLocalBuffer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["putenv"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"putenv"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [arg] = args.as_slice() else { continue };
            let Some(decl) = scopes.decl_of(*arg) else { continue };
            let local = decl.kind == DeclKind::Local
                && array_length(&decl).is_some()
                && function_of(decl.node) == function_of(call.node);
            if !local || !as_written(&scopes, call.node) {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(*arg, format!("the environment keeps pointing into the local array `{name}`"))
                .note("`putenv` does not copy its argument; use `setenv`, or a buffer that outlives the program's use")
                .emit();
        }
    }
}
