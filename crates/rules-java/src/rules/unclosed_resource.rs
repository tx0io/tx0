use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, DECLARATOR, LOCAL_VAR_DECL, METHOD_CALL, NAME, NAME_REF, NEW_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::names_type;
use crate::scope::{Scopes, Target, VarKind};
use crate::syntax::{Call, enclosing};

/// `FileInputStream in = new FileInputStream(path);` opens a file handle that only
/// `close()` gives back. A local variable that is never closed, never passed on, never
/// returned and never stored leaks the handle every time the method runs; enough of them
/// and the process runs out of file descriptors. `try (FileInputStream in = ...)` closes it
/// on every path.
///
/// Reported are local variables initialized with a new file, socket or archive object,
/// directly or wrapped in other streams, whose every use is a call of a method other than
/// `close` on them. Calls that hand on the underlying handle, as `getChannel` or
/// `getInputStream`, count as handing the resource on.
pub(crate) struct UnclosedResource(RuleInfo);

impl UnclosedResource {
    pub(crate) fn new() -> Self {
        Self(info(
            "unclosed-resource",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-772"],
            "a file, socket or archive is opened into a local variable and never closed nor handed on",
        ))
    }
}

impl Default for UnclosedResource {
    fn default() -> Self {
        Self::new()
    }
}

const OPENED: [&str; 12] = [
    "java.io.FileInputStream",
    "java.io.FileOutputStream",
    "java.io.FileReader",
    "java.io.FileWriter",
    "java.io.RandomAccessFile",
    "java.net.Socket",
    "java.net.ServerSocket",
    "java.util.zip.ZipFile",
    "java.util.jar.JarFile",
    "java.util.zip.ZipInputStream",
    "java.util.jar.JarInputStream",
    "java.nio.channels.FileChannel",
];

impl Rule for UnclosedResource {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut uses: Vec<(tx0_syntax::NodeId, SyntaxNode<'_>)> = Vec::new();
        let mut candidates = Vec::new();
        for decl in cx.nodes_of(LOCAL_VAR_DECL) {
            for declarator in decl.children().filter(|d| d.kind() == DECLARATOR) {
                let Some(init) = declarator.children().last().filter(|i| i.kind() == NEW_EXPR) else {
                    continue;
                };
                if opens(&scopes, init) {
                    candidates.push(declarator);
                }
            }
        }
        if candidates.is_empty() {
            return;
        }
        let mut unresolved: Vec<&[u8]> = Vec::new();
        for name in cx.nodes_of(NAME_REF) {
            match scopes.resolve(name) {
                Target::Variable(v) if v.kind == VarKind::Local => uses.push((v.node.id(), name)),
                Target::Unknown => unresolved.push(name.text()),
                Target::Variable(_) => {}
            }
        }
        unresolved.sort_unstable();
        uses.sort_by_key(|(id, _)| *id);
        for declarator in candidates {
            let start = uses.partition_point(|(id, _)| *id < declarator.id());
            let refs: Vec<SyntaxNode<'_>> =
                uses[start..].iter().take_while(|(id, _)| *id == declarator.id()).map(|(_, n)| *n).collect();
            let maybe_elsewhere =
                crate::decl::name(declarator).is_some_and(|n| unresolved.binary_search(&n).is_ok());
            if refs.is_empty() || maybe_elsewhere || !refs.iter().all(|r| only_called(*r, declarator)) {
                continue;
            }
            let Some(name) = declarator.child(NAME) else { continue };
            let text = cx.text_of(name).to_owned();
            cx.report(name, format!("`{text}` is opened but never closed"))
                .note("open it in a `try`-with-resources statement, which closes it on every path")
                .emit();
        }
    }
}

/// Whether an instance creation opens one of the known resources, itself or in an argument
/// it wraps.
fn opens(scopes: &Scopes<'_>, new: SyntaxNode<'_>) -> bool {
    let direct = new.child(CLASS_TYPE).is_some_and(|t| OPENED.iter().any(|q| names_type(scopes, t, q)));
    direct
        || new
            .child(tx0_java::kind::ARG_LIST)
            .and_then(|a| a.children().next())
            .is_some_and(|a| a.kind() == NEW_EXPR && opens(scopes, a))
}

/// Whether a use of the variable is only the receiver of a call other than `close`, in the
/// same body as its declaration.
fn only_called(name: SyntaxNode<'_>, declarator: SyntaxNode<'_>) -> bool {
    let Some(parent) = name.parent().filter(|p| p.kind() == METHOD_CALL) else { return false };
    if parent.first_child() != Some(name) {
        return false;
    }
    let Some(call) = Call::of(parent) else { return false };
    let same_body = enclosing(name).last() == enclosing(declarator).last();
    // A channel or stream taken from the resource keeps it open and is closed in its place.
    let hands_on = ["getChannel", "getInputStream", "getOutputStream", "getFD"].iter().any(|m| call.named(m));
    !call.named("close") && !hands_on && same_body
}
