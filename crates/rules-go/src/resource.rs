//! What a function does with a local variable that holds something to be released, such
//! as a file, a response or a transaction: which methods it calls on the variable and on
//! its fields, and whether the value may leave the function, where someone else could
//! release it.

use std::collections::HashMap;
use tx0_go::kind::{
    AMP, ARG_LIST, ASSIGN_STMT, BINARY_EXPR, CALL_EXPR, EXPR_LIST, NAME, SELECTOR_EXPR, SHORT_VAR_DECL,
    UNARY_EXPR,
};

use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{called, enclosing_function, unparen};

/// An assignment of the results of a call, `v, err := f()` or `v, err = f()`, whose first
/// target is a local variable of the function the assignment is in.
pub(crate) struct Acquired<'a> {
    /// The first target.
    pub(crate) name: SyntaxNode<'a>,
    pub(crate) target: Target<'a>,
    pub(crate) call: SyntaxNode<'a>,
    /// How many targets the assignment has.
    pub(crate) targets: usize,
    /// The `FUNC_DECL` or `FUNC_LIT` the assignment is in.
    pub(crate) function: SyntaxNode<'a>,
}

/// The assignments of a file whose only value is a call and whose first target is a local
/// variable declared in the function of the assignment, other than a named result.
pub(crate) fn acquisitions<'a>(cx: &Context<'a>, scopes: &Scopes<'a>) -> Vec<Acquired<'a>> {
    let mut out = Vec::new();
    for kind in [SHORT_VAR_DECL, ASSIGN_STMT] {
        for stmt in cx.nodes_of(kind) {
            let lists: Vec<_> = stmt.children().filter(|n| n.kind() == EXPR_LIST).collect();
            let [targets, values] = lists.as_slice() else { continue };
            let mut values = values.children().map(unparen);
            let (Some(call), None) = (values.next(), values.next()) else { continue };
            let Some(name) = targets.first_child().filter(|n| n.kind() == NAME) else { continue };
            if call.kind() != CALL_EXPR || name.text() == b"_" {
                continue;
            }
            let target = scopes.resolve(name);
            let Target::Decl(Decl { kind: DeclKind::Var, node, package_level: false, .. }) = target else {
                continue;
            };
            let Some(function) = enclosing_function(stmt) else { continue };
            if enclosing_function(node) != Some(function) {
                continue;
            }
            out.push(Acquired { name, target, call, targets: targets.children().count(), function });
        }
    }
    out
}

/// What a function does with a variable.
#[derive(Default)]
pub(crate) struct Uses<'a> {
    /// The methods called on the variable, as `Close` in `f.Close()`.
    pub(crate) methods: Vec<&'a [u8]>,
    /// The methods called on its fields, as `("Body", "Close")` in `resp.Body.Close()`.
    pub(crate) field_methods: Vec<(&'a [u8], &'a [u8])>,
    /// The value may be stored, returned or passed somewhere: as an argument, by its
    /// address, in an assignment or a composite literal.
    pub(crate) escapes: bool,
    /// The fields that may be released elsewhere: passed to a function that is not known
    /// to leave them open, as in `drain(resp.Body)`, returned, stored or assigned.
    pub(crate) escaped_fields: Vec<&'a [u8]>,
}

/// Functions that take a reader or writer and are known not to close it.
const NON_CLOSING: [(&str, &str); 20] = [
    ("bufio", "NewReader"),
    ("bufio", "NewReaderSize"),
    ("bufio", "NewScanner"),
    ("bufio", "NewWriter"),
    ("bufio", "NewWriterSize"),
    ("encoding/csv", "NewReader"),
    ("encoding/csv", "NewWriter"),
    ("encoding/json", "NewDecoder"),
    ("encoding/json", "NewEncoder"),
    ("encoding/xml", "NewDecoder"),
    ("fmt", "Fprint"),
    ("fmt", "Fprintf"),
    ("fmt", "Fprintln"),
    ("io", "Copy"),
    ("io", "CopyN"),
    ("io", "LimitReader"),
    ("io", "ReadAll"),
    ("io", "ReadFull"),
    ("io", "WriteString"),
    ("io/ioutil", "ReadAll"),
];

/// Whether an argument list belongs to a call of a function that does not close what it
/// is given.
fn non_closing(scopes: &Scopes<'_>, args: SyntaxNode<'_>) -> bool {
    args.parent()
        .and_then(|c| called(scopes, c))
        .is_some_and(|(p, f)| NON_CLOSING.iter().any(|(np, nf)| np.as_bytes() == p && nf.as_bytes() == f))
}

/// The names of a function by the declaration they resolve to, made once for all the
/// acquisitions in it: walking the function for each of them made a function with
/// thousands of `os.Open` calls quadratic.
#[derive(Default)]
pub(crate) struct Names<'a> {
    by_function: HashMap<tx0_syntax::NodeId, HashMap<tx0_syntax::TokenId, Vec<SyntaxNode<'a>>>>,
}

impl<'a> Names<'a> {
    /// The names in `function` that refer to `target`, in the order of the tree.
    pub(crate) fn of(
        &mut self,
        scopes: &Scopes<'a>,
        function: SyntaxNode<'a>,
        target: Target<'a>,
    ) -> Vec<SyntaxNode<'a>> {
        let Target::Decl(decl) = target else {
            return function
                .descendants()
                .filter(|n| n.kind() == NAME && scopes.resolve(*n) == target)
                .collect();
        };
        let by_decl = self.by_function.entry(function.id()).or_insert_with(|| {
            let mut by_decl: HashMap<tx0_syntax::TokenId, Vec<SyntaxNode<'a>>> = HashMap::new();
            for name in function.descendants().filter(|n| n.kind() == NAME) {
                if let Target::Decl(d) = scopes.resolve(name) {
                    by_decl.entry(d.name.id()).or_default().push(name);
                }
            }
            by_decl
        });
        // Names of the same declared token refer to the same declaration.
        by_decl
            .get(&decl.name.id())
            .map(|names| names.iter().copied().filter(|n| scopes.resolve(*n) == target).collect())
            .unwrap_or_default()
    }
}

/// What `function` does with the variable `target`.
pub(crate) fn uses<'a>(
    scopes: &Scopes<'a>,
    names: &mut Names<'a>,
    function: SyntaxNode<'a>,
    target: Target<'a>,
) -> Uses<'a> {
    let mut uses = Uses::default();
    for name in names.of(scopes, function, target) {
        let Some(parent) = name.parent() else { continue };
        let kind = parent.kind();
        if kind == EXPR_LIST
            && parent.parent().is_some_and(|p| {
                (p.kind() == ASSIGN_STMT || p.kind() == SHORT_VAR_DECL) && p.first_child() == Some(parent)
            })
        {
            // Assigned, not used.
            continue;
        }
        if kind == BINARY_EXPR {
            continue;
        }
        if kind == UNARY_EXPR && parent.child_token(AMP).is_some() {
            uses.escapes = true;
            continue;
        }
        if kind == ARG_LIST && non_closing(scopes, parent) {
            continue;
        }
        if kind != SELECTOR_EXPR || parent.first_child() != Some(name) {
            uses.escapes = true;
            continue;
        }
        let Some(member) = parent.child_token(tx0_go::kind::IDENT).map(tx0_syntax::SyntaxToken::text) else {
            continue;
        };
        let Some(outer) = parent.parent() else { continue };
        if is_callee(outer, parent) {
            uses.methods.push(member);
        } else if outer.kind() == SELECTOR_EXPR && outer.first_child() == Some(parent) {
            let Some(method) = outer.child_token(tx0_go::kind::IDENT).map(tx0_syntax::SyntaxToken::text)
            else {
                continue;
            };
            if outer.parent().is_some_and(|c| is_callee(c, outer)) {
                uses.field_methods.push((member, method));
            }
        } else if outer.kind() == ARG_LIST {
            if !non_closing(scopes, outer) {
                uses.escaped_fields.push(member);
            }
        } else if outer.kind() != BINARY_EXPR && outer.kind() != SELECTOR_EXPR {
            uses.escaped_fields.push(member);
        }
    }
    uses
}

fn is_callee(call: SyntaxNode<'_>, callee: SyntaxNode<'_>) -> bool {
    call.kind() == CALL_EXPR && call.first_child() == Some(callee)
}
