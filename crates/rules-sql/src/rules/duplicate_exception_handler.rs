use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXCEPTION_HANDLER, EXCEPTION_SECTION, NAME_REF};

use super::info;
use crate::syntax::parts;

/// The same exception named in two handlers of one block: only the first runs, and Oracle
/// rejects the block.
pub(crate) struct DuplicateExceptionHandler(RuleInfo);

impl DuplicateExceptionHandler {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-exception-handler",
            Tier::Default,
            Level::Error,
            &["bug"],
            "two handlers of one block catch the same exception",
        ))
    }
}

impl Default for DuplicateExceptionHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateExceptionHandler {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for section in cx.nodes_of(EXCEPTION_SECTION) {
            let mut seen: Vec<Vec<String>> = Vec::new();
            for handler in section.children().filter(|h| h.kind() == EXCEPTION_HANDLER) {
                for name in handler.children().filter(|n| n.kind() == NAME_REF) {
                    let key = parts(name);
                    if seen.contains(&key) {
                        let text = String::from_utf8_lossy(name.text()).into_owned();
                        super::report(cx, name, format!("`{text}` is already handled by an earlier handler"))
                            .emit();
                    } else {
                        seen.push(key);
                    }
                }
            }
        }
    }
}
