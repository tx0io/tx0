use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{OBJECT_EXPR, PROPERTY};

use super::{calls, info};
use crate::syntax::{Constant, constant, unparen};

/// `new BrowserWindow({ webPreferences: { nodeIntegration: true, contextIsolation: false } })`:
/// a window with Node in its pages, or without the wall between the page and the preload
/// script, lets any script that runs in the page, through cross-site scripting or a loaded
/// remote page, read files and start processes on the user's machine. Turning off
/// `webSecurity` drops the same-origin policy, and `allowRunningInsecureContent` lets an
/// HTTPS page run scripts loaded over plain HTTP (CWE-693).
///
/// Reported are, in the `webPreferences` object literal of files that use `electron`,
/// `nodeIntegration`, `nodeIntegrationInWorker`, `nodeIntegrationInSubFrames` and
/// `allowRunningInsecureContent` set to `true`, and `contextIsolation` and `webSecurity`
/// set to `false`. Test files are left alone.
pub(crate) struct ElectronUnsafeWebPreferences(RuleInfo);

impl ElectronUnsafeWebPreferences {
    pub(crate) fn new() -> Self {
        Self(info(
            "electron-unsafe-web-preferences",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-693"],
            "an Electron window gives its pages Node or turns off a protection between page and system",
        ))
    }
}

impl Default for ElectronUnsafeWebPreferences {
    fn default() -> Self {
        Self::new()
    }
}

/// The options, the value that makes each unsafe, and what it does then.
const OPTIONS: &[(&str, bool, &str)] = &[
    ("nodeIntegration", true, "gives the page's scripts Node, with access to files and processes"),
    ("nodeIntegrationInWorker", true, "gives the page's workers Node, with access to files and processes"),
    (
        "nodeIntegrationInSubFrames",
        true,
        "gives the scripts of frames Node, with access to files and processes",
    ),
    ("contextIsolation", false, "lets the page's scripts reach into the preload script and its Node APIs"),
    ("webSecurity", false, "turns off the same-origin policy for the window"),
    ("allowRunningInsecureContent", true, "lets an HTTPS page run scripts loaded over plain HTTP"),
];

impl Rule for ElectronUnsafeWebPreferences {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PROPERTY]).text(&["webPreferences"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || !cx.text_has("electron") {
            return;
        }
        let mut found = Vec::new();
        for property in cx.nodes_of(PROPERTY) {
            if calls::property_name(property).as_deref() != Some(b"webPreferences".as_slice()) {
                continue;
            }
            let Some(object) = property.children().last().map(unparen).filter(|o| o.kind() == OBJECT_EXPR)
            else {
                continue;
            };
            for (name, unsafe_value, what) in OPTIONS {
                if let Some(value) = calls::property(object, name)
                    && constant(value) == Some(Constant::Bool(*unsafe_value))
                {
                    found.push((value, format!("`{name}: {unsafe_value}` {what}")));
                }
            }
        }
        for (value, message) in found {
            cx.report(value, message)
                .note("keep the defaults: no Node in pages, context isolation and web security on; expose what the page needs through a preload script with `contextBridge`")
                .emit();
        }
    }
}
