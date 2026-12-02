use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};
use tx0_ts::kind::{MEMBER_EXPR, NAME_REF};

use super::info;
use crate::scope::{Scopes, Target};

/// `window`, `self` and `global` each name the global object in only some environments:
/// browsers, workers and Node. `globalThis` names it in all of them, so code that uses it
/// runs unchanged in each.
///
/// Reported are member accesses on `window`, `self` or `global` when the name is not
/// declared in the file, as `window.setTimeout`. Plain uses such as `window` passed as an
/// argument, which may mean the window rather than the global object, are left alone, and
/// so are accesses to properties that only the window has, such as `window.location` or
/// `window.document`.
///
/// Not reported in a file whose `package.json` names an older Node in `engines.node`:
/// `globalThis` came with Node 12.
pub(crate) struct EnvironmentSpecificGlobal(RuleInfo);

impl EnvironmentSpecificGlobal {
    pub(crate) fn new() -> Self {
        Self(info(
            "environment-specific-global",
            Tier::All,
            Level::Warning,
            &["style"],
            "a member is read from a name for the global object that only some environments define",
        ))
    }
}

impl Default for EnvironmentSpecificGlobal {
    fn default() -> Self {
        Self::new()
    }
}

/// Properties that belong to the browser window rather than to every global object.
const WINDOW_ONLY: [&[u8]; 12] = [
    b"location",
    b"document",
    b"history",
    b"navigator",
    b"innerWidth",
    b"innerHeight",
    b"devicePixelRatio",
    b"getComputedStyle",
    b"matchMedia",
    b"open",
    b"opener",
    b"parent",
];

impl Rule for EnvironmentSpecificGlobal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NAME_REF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::api_before(cx, (12, 0)) {
            return;
        }
        let scopes = Scopes::of(cx);
        for name in cx.nodes_of(NAME_REF) {
            if !matches!(name.text(), b"window" | b"self" | b"global") {
                continue;
            }
            let Some(member) =
                name.parent().filter(|p| p.kind() == MEMBER_EXPR && p.first_child() == Some(name))
            else {
                continue;
            };
            if member.last_token().is_some_and(|t| WINDOW_ONLY.contains(&t.text())) {
                continue;
            }
            if !matches!(scopes.resolve(name), Target::Unknown | Target::Global(_)) {
                continue;
            }
            let message = format!(
                "`{}` names the global object in one environment; `globalThis` names it in all",
                String::from_utf8_lossy(name.text())
            );
            cx.report(name, message).emit();
        }
    }
}
