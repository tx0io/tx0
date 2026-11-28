use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ALIAS_SPEC, AMP, ARRAY_TYPE, ASSIGN_STMT, COLON_EQ, COMPOSITE_LIT, ELLIPSIS, EQ, EXPR_LIST, FIELD_DECL,
    FUNC_DECL, FUNC_LIT, IDENT, MAP_TYPE, NAME, PARAM_DECL, PARAM_LIST, PAREN_TYPE, POINTER_TYPE,
    RANGE_CLAUSE, RECEIVER, SELECTOR_EXPR, SHORT_VAR_DECL, SLICE_TYPE, STAR, STRUCT_TYPE, TYPE_NAME,
    TYPE_PARAMS, TYPE_SPEC, UNARY_EXPR, VAR_SPEC,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxNode, SyntaxToken};

use super::info;
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::unparen;

/// A `sync.Mutex`, `sync.WaitGroup` or another type of `sync` that must not be copied,
/// copied by value: as a parameter or receiver, as the value of a `range` loop, or by an
/// assignment. The copy has its own state, so locking it or waiting on it does nothing to
/// the original.
///
/// A type contains such a value when it is one, or when it is declared in the file as a
/// struct with such a field, an array of such values, or a type defined as one, so a
/// value whose type is declared in another file is never reported. A copy by assignment is
/// reported when the value is a variable whose type is written in its declaration or
/// given by a composite literal, or `*p` for a pointer `p` declared so; `sync` and the
/// types are resolved through the file.
///
/// The rule is in the recommended tier until its precision has been measured: the code it
/// was checked on contains no copied locks at all.
pub(crate) struct CopiedLock(RuleInfo);

impl CopiedLock {
    pub(crate) fn new() -> Self {
        Self(info(
            "copied-lock",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a value that contains a lock is copied",
        ))
    }
}

impl Default for CopiedLock {
    fn default() -> Self {
        Self::new()
    }
}

/// The types of `sync` that must not be copied after first use.
const NO_COPY: [&str; 7] = ["Cond", "Map", "Mutex", "Once", "Pool", "RWMutex", "WaitGroup"];

/// How deeply declared types are followed into each other.
const MAX_DEPTH: u8 = 8;

impl Rule for CopiedLock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.imports(&["sync"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"sync") {
            return;
        }
        let scopes = Scopes::of(cx);
        for node in tree.root().descendants() {
            let kind = node.kind();
            if kind == FUNC_DECL || kind == FUNC_LIT {
                for part in node.children().filter(|n| n.kind() == RECEIVER || n.kind() == PARAM_LIST) {
                    for param in part.children().filter(|n| n.kind() == PARAM_DECL) {
                        check_param(cx, &scopes, param, part.kind() == RECEIVER);
                    }
                }
            } else if kind == RANGE_CLAUSE {
                check_range(cx, &scopes, node);
            } else if kind == SHORT_VAR_DECL
                || kind == VAR_SPEC
                || (kind == ASSIGN_STMT && node.child_token(EQ).is_some())
            {
                check_assignment(cx, &scopes, node);
            }
        }
    }
}

fn check_param(cx: &mut Context<'_>, scopes: &Scopes<'_>, param: SyntaxNode<'_>, receiver: bool) {
    if param.child_token(ELLIPSIS).is_some() {
        return;
    }
    let Some(ty) = param.children().next() else { return };
    let Some(lock) = contained_lock(scopes, ty, 0) else { return };
    let what = if receiver { "receiver" } else { "parameter" };
    let name = param.child_token(IDENT).map(|t| String::from_utf8_lossy(t.text()).into_owned());
    let subject = name.map_or_else(|| format!("this {what}"), |name| format!("the {what} `{name}`"));
    let (message, note) = (
        format!("{subject} copies {}", describe(cx, scopes, ty, lock)),
        format!("pass a pointer, `*{}`, so that the lock is shared", cx.text_of(ty)),
    );
    cx.report(param, message).note(note).emit();
}

/// `for _, v := range values`, where `values` holds locks by value.
fn check_range(cx: &mut Context<'_>, scopes: &Scopes<'_>, clause: SyntaxNode<'_>) {
    let Some(targets) = clause.child(EXPR_LIST) else { return };
    let targets: Vec<SyntaxNode<'_>> = targets.children().collect();
    let [_, value] = targets.as_slice() else { return };
    if value.kind() == NAME && value.text() == b"_" {
        return;
    }
    let Some(ranged) = clause.children().nth(1).map(unparen).filter(|n| n.kind() == NAME) else { return };
    let Some(element) = declared_type(scopes, ranged).and_then(element_type) else { return };
    let Some(lock) = contained_lock(scopes, element, 0) else { return };
    let declares = if clause.child_token(COLON_EQ).is_some() { "variable" } else { "assignment" };
    cx.report(*value, format!("this range {declares} copies {}", describe(cx, scopes, element, lock)))
        .note("range over the indices and take the address of each element instead")
        .emit();
}

/// `a := b`, `var a = b` and `a = b`, and `*p` for `b`, where `b` holds a lock by value.
fn check_assignment(cx: &mut Context<'_>, scopes: &Scopes<'_>, assignment: SyntaxNode<'_>) {
    let Some(values) = assignment.children().filter(|n| n.kind() == EXPR_LIST).last() else { return };
    let values: Vec<SyntaxNode<'_>> = values.children().collect();
    let targets: Vec<&[u8]> = if assignment.kind() == VAR_SPEC {
        assignment.child_tokens().filter(|t| t.kind() == IDENT).map(SyntaxToken::text).collect()
    } else {
        assignment.first_child().map(|l| l.children().map(SyntaxNode::text).collect()).unwrap_or_default()
    };
    if targets.len() != values.len() {
        return;
    }
    for (target, value) in targets.into_iter().zip(values) {
        if target == b"_" {
            continue;
        }
        let Some(ty) = copied_type(scopes, unparen(value)) else { continue };
        if let Some(lock) = contained_lock(scopes, ty, 0) {
            cx.report(value, format!("this assignment copies {}", describe(cx, scopes, ty, lock)))
                .note("assign a pointer instead, so that the lock is shared")
                .emit();
        }
    }
}

/// The type of the value that an expression copies: that of a variable `v`, or what a
/// pointer `p` points to in `*p`.
fn copied_type<'a>(scopes: &Scopes<'a>, value: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
    if value.kind() == UNARY_EXPR && value.child_token(STAR).is_some() {
        let pointer = declared_type(scopes, unparen(value.first_child()?))?;
        return (pointer.kind() == POINTER_TYPE).then(|| pointer.first_child()).flatten();
    }
    declared_type(scopes, value)
}

/// The type of a variable, parameter or receiver as its declaration gives it: written out,
/// or as the type of a composite literal it is initialized with.
fn declared_type<'a>(scopes: &Scopes<'a>, name: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
    if name.kind() != NAME {
        return None;
    }
    let Target::Decl(Decl { kind, ty, value, .. }) = scopes.resolve(name) else { return None };
    if !matches!(kind, DeclKind::Var | DeclKind::Param | DeclKind::Receiver | DeclKind::Result) {
        return None;
    }
    ty.or_else(|| {
        let value = unparen(value?);
        if value.kind() == UNARY_EXPR && value.child_token(AMP).is_some() {
            return None;
        }
        (value.kind() == COMPOSITE_LIT).then(|| value.first_child()).flatten()
    })
}

/// The element type of an array, slice or map type, or of a pointer to an array.
fn element_type(ty: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let ty = match ty.kind() {
        k if k == POINTER_TYPE => ty.first_child().filter(|t| t.kind() == ARRAY_TYPE)?,
        _ => ty,
    };
    [ARRAY_TYPE, SLICE_TYPE, MAP_TYPE].contains(&ty.kind()).then(|| ty.children().last()).flatten()
}

/// The type of `sync` that a value of type `ty` contains, if any.
fn contained_lock(scopes: &Scopes<'_>, ty: SyntaxNode<'_>, depth: u8) -> Option<&'static str> {
    if depth > MAX_DEPTH {
        return None;
    }
    match ty.kind() {
        // A composite literal writes its type as an expression: `T{}` or `sync.Mutex{}`.
        k if k == TYPE_NAME || k == NAME || k == SELECTOR_EXPR => {
            if let Some((path, member)) = scopes.imported(ty) {
                return NO_COPY.iter().find(|n| path == b"sync" && n.as_bytes() == member).copied();
            }
            let target = if k == TYPE_NAME { scopes.resolve_type_name(ty) } else { scopes.resolve(ty) };
            let Target::Decl(Decl { kind: DeclKind::Type, node: spec, .. }) = target else { return None };
            let underlying = spec.children().filter(|n| n.kind() != TYPE_PARAMS).last()?;
            let declared = spec.kind() == TYPE_SPEC || spec.kind() == ALIAS_SPEC;
            declared.then(|| contained_lock(scopes, underlying, depth + 1)).flatten()
        }
        k if k == STRUCT_TYPE => ty
            .children()
            .filter(|f| f.kind() == FIELD_DECL)
            .find_map(|field| contained_lock(scopes, field.first_child()?, depth + 1)),
        k if k == ARRAY_TYPE => contained_lock(scopes, ty.children().last()?, depth + 1),
        k if k == PAREN_TYPE => contained_lock(scopes, ty.first_child()?, depth + 1),
        _ => None,
    }
}

/// ``a `sync.Mutex` `` for the lock itself, `` `T`, which contains a `sync.Mutex` ``
/// for another type.
fn describe(cx: &Context<'_>, scopes: &Scopes<'_>, ty: SyntaxNode<'_>, lock: &str) -> String {
    if scopes.imported(ty).is_some() {
        format!("a `sync.{lock}`")
    } else {
        format!("`{}`, which contains a `sync.{lock}`", cx.text_of(ty))
    }
}
