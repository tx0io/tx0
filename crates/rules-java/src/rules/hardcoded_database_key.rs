use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, is_string_literal};
use crate::syntax::{Call, unparen};

/// The key of an encrypted `SQLCipher` or Realm database protects the data only while it is
/// secret. A key in a string literal ships inside the app and is one decompilation away.
///
/// Reported is a string literal passed as the key to `getWritableDatabase`,
/// `getReadableDatabase` or `openOrCreateDatabase`, or turned into bytes for Realm's
/// `encryptionKey`.
pub(crate) struct HardcodedDatabaseKey(RuleInfo);

impl HardcodedDatabaseKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-database-key",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-321"],
            "an encrypted mobile database is opened with a key written into the code, which anyone with the app can read",
        ))
    }
}

impl Default for HardcodedDatabaseKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedDatabaseKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(
            cx,
            &["getWritableDatabase", "getReadableDatabase", "openOrCreateDatabase", "encryptionKey"],
        ) {
            let literal = if call.named("encryptionKey") {
                call.arguments()
                    .next()
                    .map(unparen)
                    .and_then(Call::of)
                    .is_some_and(|c| c.named("getBytes") && c.receiver.is_some_and(is_string_literal))
            } else if call.named("openOrCreateDatabase") {
                call.arguments().nth(1).is_some_and(is_string_literal)
            } else {
                call.arg_count() == 1 && call.arguments().next().is_some_and(is_string_literal)
            };
            if literal {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "the key of this database is written into the code").emit();
        }
    }
}
