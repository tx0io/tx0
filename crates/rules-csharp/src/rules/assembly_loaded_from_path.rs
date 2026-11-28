use crate::syntax::calls_named;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Assembly.LoadFrom`, `LoadFile` and `UnsafeLoadFrom` load and later run code from a file.
/// If the path or the directory can be influenced by someone else, so can the code. Plugin
/// hosts are the deliberate use and can suppress the finding.
pub(crate) struct AssemblyLoadedFromPath(RuleInfo);

impl AssemblyLoadedFromPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "assembly-loaded-from-path",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-829"],
            "an assembly is loaded from a file path, which runs whatever code is at that path",
        ))
    }
}

impl Default for AssemblyLoadedFromPath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssemblyLoadedFromPath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["LoadFrom", "LoadFile", "UnsafeLoadFrom"]) {
            if call.receiver_is(&["Assembly", "System.Reflection.Assembly"]) {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`Assembly.{name}` loads code from a file path")).emit();
            }
        }
    }
}
