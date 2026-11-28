use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BASE_LIST, CLASS_DECL, FIELD_DECL, NAME, OBJECT_CREATION, STATIC_KW, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, members, name_text};
use crate::types::{type_child, type_text};

use super::info;

/// A field that holds a disposable resource ties the resource's lifetime to the object. If
/// the class is not disposable itself, nobody can release the resource early: files stay
/// open, timers keep firing and connections stay in use until the finalizer runs, if ever.
/// The rule reports such fields, initialized with `new` of a well-known disposable type, in
/// classes without a base list; a class with a base type may inherit `IDisposable`.
pub(crate) struct DisposableOwnerNotDisposable(RuleInfo);

impl DisposableOwnerNotDisposable {
    pub(crate) fn new() -> Self {
        Self(info(
            "disposable-owner-not-disposable",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a class creates a stream, timer, connection or similar resource in a field but does not implement `IDisposable`",
        ))
    }
}

impl Default for DisposableOwnerNotDisposable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DisposableOwnerNotDisposable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            if class.child(BASE_LIST).is_some() || has_modifier(class, STATIC_KW) {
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
                    let class_name = name_text(class);
                    let field_name = name_text(declarator);
                    cx.report(
                        declarator.child(NAME).unwrap_or(declarator),
                        format!("`{class_name}` owns the `{ty}` in `{field_name}` but is not disposable"),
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
