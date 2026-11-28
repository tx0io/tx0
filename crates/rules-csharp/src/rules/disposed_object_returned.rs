use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BLOCK, IDENT, LOCAL_DECL, NAME, NAME_REF, RETURN_STMT, USING_KW, USING_STMT, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{BODIES, unparen};

use super::info;

/// `using var stream = Open(); return stream;` disposes the stream on the way out, so the
/// caller receives an object that can no longer be used. The same holds for a variable
/// declared in a `using (...)` statement and returned from inside it. Either the method
/// gives up ownership, and drops the `using`, or it finishes the work itself.
pub(crate) struct DisposedObjectReturned(RuleInfo);

impl DisposedObjectReturned {
    pub(crate) fn new() -> Self {
        Self(info(
            "disposed-object-returned",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a method returns the variable of a `using`, which is disposed as the method returns",
        ))
    }
}

impl Default for DisposedObjectReturned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DisposedObjectReturned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["using"]) {
            return;
        }
        for ret in cx.nodes_of(RETURN_STMT) {
            let Some(value) = ret.first_child().map(unparen).filter(|v| v.kind() == NAME_REF) else {
                continue;
            };
            let Some(name) = value.child_token(IDENT).map(tx0_syntax::SyntaxToken::text) else { continue };
            if using_declares(ret, name) {
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(value, format!("`{shown}` is disposed by its `using` as the method returns it"))
                    .emit();
            }
        }
    }
}

/// Whether a `using` around the return, or a `using` declaration before it in an enclosing
/// block, declares `name`.
fn using_declares(ret: SyntaxNode<'_>, name: &[u8]) -> bool {
    let declares = |decl: SyntaxNode<'_>| {
        decl.children()
            .filter(|d| d.kind() == VAR_DECLARATOR)
            .any(|d| d.child(NAME).is_some_and(|n| n.text() == name))
    };
    for ancestor in ret.ancestors().take_while(|a| !BODIES.contains(&a.kind())) {
        if ancestor.kind() == USING_STMT && ancestor.child(LOCAL_DECL).is_some_and(declares) {
            return true;
        }
        if ancestor.kind() == BLOCK {
            let start = ret.text_range().start;
            let found = ancestor
                .children()
                .take_while(|c| c.text_range().end <= start)
                .filter(|c| c.kind() == LOCAL_DECL && c.child_tokens().any(|t| t.kind() == USING_KW))
                .any(declares);
            if found {
                return true;
            }
        }
    }
    false
}
