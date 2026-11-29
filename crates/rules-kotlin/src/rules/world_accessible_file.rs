use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `file.setReadable(true, false)` and `setWritable(true, false)` grant the permission to all
/// users, not just the owner, and Android's `MODE_WORLD_READABLE` and `MODE_WORLD_WRITEABLE` do
/// the same for app files. Other users or apps can then read secrets or change data the program
/// trusts.
pub(crate) struct WorldAccessibleFile(RuleInfo);

impl WorldAccessibleFile {
    pub(crate) fn new() -> Self {
        Self(info(
            "world-accessible-file",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-732"],
            "a file is made readable or writable by every user of the system",
        ))
    }
}

impl Default for WorldAccessibleFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WorldAccessibleFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Each finding names one of these, which the text then contains.
        let calls = ["setReadable", "setWritable", "setExecutable"].iter().any(|n| cx.text_has(n));
        let modes = cx.text_has("MODE_WORLD_");
        for node in cx.nodes_of(CALL_EXPR).take_while(|_| calls) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(name, "setReadable" | "setWritable" | "setExecutable") || call.receiver().is_none() {
                continue;
            }
            let args = call.args();
            let [grant, owner_only] = args.as_slice() else { continue };
            if is_literal(*grant, &[TRUE_KW]) && is_literal(*owner_only, &[FALSE_KW]) {
                cx.report(node, format!("`{name}(true, false)` grants the permission to every user")).emit();
            }
        }
        if !modes {
            return;
        }
        for node in cx.nodes_of(NAME_REF) {
            let name = text(node);
            if !matches!(name, "MODE_WORLD_READABLE" | "MODE_WORLD_WRITEABLE") {
                continue;
            }
            cx.report(node, format!("`{name}` lets every app access the file")).emit();
        }
        for node in cx.nodes_of(DOT_EXPR) {
            let Some(last) = node.last_token() else { continue };
            let name = token_text(last);
            if !matches!(name, "MODE_WORLD_READABLE" | "MODE_WORLD_WRITEABLE") {
                continue;
            }
            cx.report(node, format!("`{name}` lets every app access the file")).emit();
        }
    }
}
