use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FIELD_DECL, IDENT, STRUCT_TYPE, TYPE_NAME, TYPE_SPEC};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};

/// `type Cache struct { sync.Mutex; items map[string]int }`: an embedded mutex promotes
/// `Lock` and `Unlock` to methods of the exported type, so any user of the package can
/// lock the cache and the locking becomes part of its API. A named, unexported field keeps
/// the lock inside the package.
///
/// Reported are `sync.Mutex` and `sync.RWMutex` embedded, without a pointer, in an exported
/// struct type.
pub(crate) struct ExportedEmbeddedMutex(RuleInfo);

impl ExportedEmbeddedMutex {
    pub(crate) fn new() -> Self {
        Self(info(
            "exported-embedded-mutex",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an exported struct embeds a mutex, which makes `Lock` and `Unlock` part of its API",
        ))
    }
}

impl Default for ExportedEmbeddedMutex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExportedEmbeddedMutex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"sync") || !cx.text().contains("Mutex") {
            return;
        }
        let scopes = Scopes::of(cx);
        for spec in cx.nodes_of(TYPE_SPEC) {
            let exported =
                spec.child_token(IDENT).is_some_and(|n| n.text().first().is_some_and(u8::is_ascii_uppercase));
            let Some(body) = spec.children().find(|c| c.kind() == STRUCT_TYPE).filter(|_| exported) else {
                continue;
            };
            for field in body.children().filter(|c| c.kind() == FIELD_DECL) {
                // An embedded field has a type and no names of its own.
                if field.child_token(IDENT).is_some() || field.child_token(tx0_go::kind::STAR).is_some() {
                    continue;
                }
                let Some(ty) = field.children().find(|c| c.kind() == TYPE_NAME) else { continue };
                if matches!(scopes.imported(ty), Some((b"sync", b"Mutex" | b"RWMutex"))) {
                    cx.report(ty, format!("embedding `{}` exports its `Lock` and `Unlock`", cx.text_of(ty)))
                        .note("make it a named, unexported field")
                        .emit();
                }
            }
        }
    }
}
