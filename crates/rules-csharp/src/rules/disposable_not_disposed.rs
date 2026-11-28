use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ASSIGN_EXPR, CONDITIONAL_ACCESS, FOR_STMT, IDENT, LOCAL_DECL, MEMBER_ACCESS, NAME, NAME_REF,
    OBJECT_CREATION, USING_KW, USING_STMT, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::unparen;
use crate::types::{type_child, type_text};

/// `var reader = new StreamReader(path);` without `using` keeps the file open until the
/// garbage collector finalizes the reader, which may be never in a long-running process.
/// `using var reader = ...` closes it at the end of the scope. Reported are locals created
/// with `new` of common types that hold operating system resources and that are not
/// disposed, returned, stored in a field or passed to another call in the method.
pub(crate) struct DisposableNotDisposed(RuleInfo);

impl DisposableNotDisposed {
    pub(crate) fn new() -> Self {
        Self(info(
            "disposable-not-disposed",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a stream, reader, writer or connection created in a method is never disposed",
        ))
    }
}

impl Default for DisposableNotDisposed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DisposableNotDisposed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const TYPES: [&str; 12] = [
            "FileStream",
            "StreamReader",
            "StreamWriter",
            "BinaryReader",
            "BinaryWriter",
            "SqlConnection",
            "NpgsqlConnection",
            "TcpClient",
            "Socket",
            "Process",
            "Timer",
            "CancellationTokenSource",
        ];
        for decl in cx.nodes_of(LOCAL_DECL) {
            if decl.child_tokens().any(|t| t.kind() == USING_KW)
                || decl.parent().is_some_and(|p| p.kind() == USING_STMT || p.kind() == FOR_STMT)
            {
                continue;
            }
            for declarator in decl.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let Some(init) = declarator.children().filter(|c| c.kind() != NAME).last().map(unparen)
                else {
                    continue;
                };
                if init.kind() != OBJECT_CREATION {
                    continue;
                }
                let Some(ty) = type_child(init).map(type_text) else { continue };
                let simple = ty.rsplit('.').next().unwrap_or(&ty).to_owned();
                if !TYPES.contains(&simple.as_str()) {
                    continue;
                }
                let Some(name) = declarator.child(NAME).map(|n| n.text().to_vec()) else { continue };
                let Some(scope) = decl.parent() else { continue };
                if escapes(scope, &name) {
                    continue;
                }
                let shown = String::from_utf8_lossy(&name).into_owned();
                cx.report(declarator, format!("the `{simple}` in `{shown}` is never disposed"))
                    .note("declare it with `using`")
                    .emit();
            }
        }
    }
}

/// Whether a variable is disposed, closed, returned, assigned somewhere, passed to a call or
/// captured in its scope: any use other than as the receiver of a call that is not
/// `Dispose` or `Close`.
fn escapes(scope: SyntaxNode<'_>, name: &[u8]) -> bool {
    scope.descendants().filter(|n| n.kind() == NAME_REF && n.text() == name).any(|use_| {
        let Some(parent) = use_.parent() else { return true };
        if parent.kind() == MEMBER_ACCESS && parent.first_child().is_some_and(|f| f.id() == use_.id()) {
            let member = parent
                .child_tokens()
                .filter(|t| t.kind() == IDENT)
                .last()
                .map(|t| t.text().to_vec())
                .unwrap_or_default();
            return matches!(member.as_slice(), b"Dispose" | b"Close" | b"DisposeAsync" | b"Kill" | b"Stop");
        }
        if parent.kind() == CONDITIONAL_ACCESS {
            return true;
        }
        if parent.kind() == ASSIGN_EXPR && parent.first_child().is_some_and(|f| f.id() == use_.id()) {
            return false;
        }
        true
    })
}
