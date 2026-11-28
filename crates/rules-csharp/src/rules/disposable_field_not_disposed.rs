use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BASE_LIST, CLASS_DECL, FIELD_DECL, METHOD_DECL, NAME, OBJECT_CREATION, STATIC_KW, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, members, mentions, name, name_text};
use crate::types::{type_child, type_text};

use super::info;

/// A class that implements `IDisposable` promises to release what it owns. A field
/// initialized with `new` of a well-known disposable type, such as a stream, a timer or a
/// `CancellationTokenSource`, that `Dispose`, `DisposeAsync`, `Dispose(bool)` and `Close`
/// never mention, is not released with the object.
pub(crate) struct DisposableFieldNotDisposed(RuleInfo);

impl DisposableFieldNotDisposed {
    pub(crate) fn new() -> Self {
        Self(info(
            "disposable-field-not-disposed",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a disposable class creates a resource in a field that none of its dispose methods mentions",
        ))
    }
}

impl Default for DisposableFieldNotDisposed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DisposableFieldNotDisposed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            let disposable = class
                .child(BASE_LIST)
                .is_some_and(|l| l.text().windows(11).any(|w| w == b"IDisposable" || w == b"IAsyncDispo"));
            if !disposable {
                continue;
            }
            let disposers: Vec<_> = members(class)
                .filter(|m| {
                    m.kind() == METHOD_DECL
                        && name(*m).is_some_and(|n| {
                            matches!(
                                n,
                                b"Dispose"
                                    | b"DisposeAsync"
                                    | b"Close"
                                    | b"DisposeCore"
                                    | b"DisposeAsyncCore"
                            )
                        })
                })
                .collect();
            if disposers.is_empty() {
                continue;
            }
            for field in members(class).filter(|m| m.kind() == FIELD_DECL && !has_modifier(*m, STATIC_KW)) {
                for declarator in field.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                    let Some(created) = declarator.children().find(|c| c.kind() == OBJECT_CREATION) else {
                        continue;
                    };
                    let Some(ty) = type_child(created).map(type_text) else { continue };
                    if !DISPOSABLE.contains(&ty.rsplit('.').next().unwrap_or(&ty)) {
                        continue;
                    }
                    let Some(field_name) = declarator.child(NAME) else { continue };
                    if disposers.iter().any(|d| mentions(*d, field_name.text())) {
                        continue;
                    }
                    let shown = name_text(declarator);
                    cx.report(
                        field_name,
                        format!("`{shown}` holds a `{ty}` that no dispose method releases"),
                    )
                    .emit();
                }
            }
        }
    }
}

const DISPOSABLE: [&str; 18] = [
    "FileStream",
    "MemoryStream",
    "StreamReader",
    "StreamWriter",
    "BinaryReader",
    "BinaryWriter",
    "HttpClient",
    "Timer",
    "SemaphoreSlim",
    "CancellationTokenSource",
    "SqlConnection",
    "SqlCommand",
    "Process",
    "ManualResetEvent",
    "AutoResetEvent",
    "ManualResetEventSlim",
    "ReaderWriterLockSlim",
    "FileSystemWatcher",
];
