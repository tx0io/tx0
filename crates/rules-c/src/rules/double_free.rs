use tx0_c::kind::{
    AMP, CALL_EXPR, COMPOUND_STMT, DECLARATION, EXPR_STMT, FUNCTION_DEF, NAME_REF, PREFIX_EXPR,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, known_function, library_function};
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{Call, is_directive, unparen};

/// `free(p); ... free(p);` in a row: the second call frees memory that is already free,
/// which corrupts the heap.
///
/// Both calls must be statements of the same block, and `p` a local variable or parameter
/// whose address is never taken in the function. The statements between them may not
/// mention `p`, carry a label, hold a directive, or call anything but functions of the C
/// library, since a function of the program may not return or a macro may do anything.
pub(crate) struct DoubleFree(RuleInfo);

impl DoubleFree {
    pub(crate) fn new() -> Self {
        Self(info("double-free", Tier::Default, Level::Warning, &["bug"], "memory is freed twice in a row"))
    }
}

impl Default for DoubleFree {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubleFree {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"free") {
            return;
        }
        for block in tree.root().descendants().filter(|n| n.kind() == COMPOUND_STMT) {
            let statements: Vec<_> = block.children().collect();
            for (i, first) in statements.iter().enumerate() {
                let Some((decl, _)) = freed(&scopes, *first) else { continue };
                if address_taken(&scopes, decl, block) || !as_written(&scopes, *first) {
                    continue;
                }
                for next in &statements[i + 1..] {
                    if let Some((again, call)) = freed(&scopes, *next) {
                        if again == decl {
                            let name = String::from_utf8_lossy(decl.name.text()).into_owned();
                            cx.report(call, format!("`{name}` is freed a second time"))
                                .label(*first, "freed here before")
                                .note("freeing memory twice corrupts the heap")
                                .emit();
                        }
                        break;
                    }
                    if !harmless(&scopes, *next, decl) {
                        break;
                    }
                }
            }
        }
    }
}

/// The variable a statement `free(p);` frees, and the call.
fn freed<'a>(scopes: &Scopes<'a>, stmt: SyntaxNode<'a>) -> Option<(Decl<'a>, SyntaxNode<'a>)> {
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    let call = Call::of(stmt.first_child()?)?;
    if call.name() != b"free" {
        return None;
    }
    let args = call.arguments()?;
    let [arg] = args.as_slice() else { return None };
    let decl = scopes.decl_of(*arg)?;
    (matches!(decl.kind, DeclKind::Local | DeclKind::Parameter) && decl.certain())
        .then_some((decl, call.node))
}

/// Whether `&p` appears anywhere in the function around a block.
fn address_taken(scopes: &Scopes<'_>, decl: Decl<'_>, block: SyntaxNode<'_>) -> bool {
    let function = block.ancestors().find(|a| a.kind() == FUNCTION_DEF).unwrap_or(block);
    function.descendants().any(|n| {
        n.kind() == PREFIX_EXPR
            && n.child_token(AMP).is_some()
            && n.first_child().map(unparen).is_some_and(|o| scopes.decl_of(o) == Some(decl))
    })
}

/// Whether a statement between the two calls certainly runs to its end without touching
/// the variable.
fn harmless(scopes: &Scopes<'_>, stmt: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    if is_directive(stmt.kind()) || !(stmt.kind() == EXPR_STMT || stmt.kind() == DECLARATION) {
        return false;
    }
    stmt.descendants().all(|n| match n.kind() {
        k if k == NAME_REF => {
            !matches!(scopes.resolve(n), Target::Decl(d) if d == decl) && n.text() != decl.name.text()
        }
        k if k == CALL_EXPR => Call::of(n).is_some_and(|c| {
            let name = c.name();
            known_function(scopes, name)
                && !scopes.declares_function(name)
                && ![&b"free"[..], b"exit", b"abort"].contains(&name)
        }),
        _ => !crate::syntax::is_statement(n.kind()) || n == stmt,
    })
}
