//! Angular classes, their decorators and metadata, as the Angular rules find them.

use tx0_rule::Context;
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    CALL_EXPR, CLASS_BODY, CLASS_DECL, DECORATOR, IMPLEMENTS_CLAUSE, METHOD, NAME_REF, OBJECT_EXPR,
};

use crate::syntax::{arguments, callee, member_name_token, token_str, unparen};

/// The lifecycle hooks of Angular with the interface each belongs to.
pub(super) const LIFECYCLE: &[(&str, &str)] = &[
    ("ngOnChanges", "OnChanges"),
    ("ngOnInit", "OnInit"),
    ("ngDoCheck", "DoCheck"),
    ("ngAfterContentInit", "AfterContentInit"),
    ("ngAfterContentChecked", "AfterContentChecked"),
    ("ngAfterViewInit", "AfterViewInit"),
    ("ngAfterViewChecked", "AfterViewChecked"),
    ("ngOnDestroy", "OnDestroy"),
];

/// A class decorated as an Angular component, directive, pipe, service or module.
#[derive(Clone, Copy, Debug)]
pub(super) struct Decorated<'a> {
    pub(super) class: SyntaxNode<'a>,
    /// `Component`, `Directive`, `Pipe`, `Injectable` or `NgModule`.
    pub(super) kind: &'a str,
    /// The metadata object given to the decorator.
    pub(super) metadata: Option<SyntaxNode<'a>>,
}

impl<'a> Decorated<'a> {
    pub(super) fn body(&self) -> Option<SyntaxNode<'a>> {
        self.class.child(CLASS_BODY)
    }

    /// The methods of the class with their names.
    pub(super) fn methods(&self) -> Vec<(&'a str, SyntaxNode<'a>)> {
        self.body()
            .map(|b| {
                b.children()
                    .filter(|m| m.kind() == METHOD)
                    .filter_map(|m| Some((token_str(member_name_token(m)?), m)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The names in the `implements` clause.
    pub(super) fn implements(&self) -> Vec<&'a [u8]> {
        self.class
            .child(IMPLEMENTS_CLAUSE)
            .map(|c| c.children().map(|t| t.first_child().map_or(t.text(), |e| e.text())).collect())
            .unwrap_or_default()
    }
}

/// The name a decorator calls or names, as `Component` for `@Component({...})`.
pub(super) fn decorator_name(decorator: SyntaxNode<'_>) -> Option<&str> {
    let expr = unparen(decorator.first_child()?);
    let target = if expr.kind() == CALL_EXPR { callee(expr)? } else { expr };
    (target.kind() == NAME_REF).then(|| token_str(target.first_token().expect("a name has a token")))
}

/// The arguments of a decorator call, empty for a decorator that is not called.
pub(super) fn decorator_args(decorator: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    decorator.first_child().map(unparen).filter(|e| e.kind() == CALL_EXPR).map(arguments).unwrap_or_default()
}

/// Whether the file imports Angular.
pub(super) fn uses_angular(cx: &Context<'_>) -> bool {
    cx.text().contains("@angular/")
}

/// The Angular classes of the file.
pub(super) fn classes<'a>(cx: &Context<'a>) -> Vec<Decorated<'a>> {
    if !uses_angular(cx) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for class in cx.nodes_of(CLASS_DECL) {
        for decorator in class.children().filter(|c| c.kind() == DECORATOR) {
            let Some(name) = decorator_name(decorator) else { continue };
            if !matches!(name, "Component" | "Directive" | "Pipe" | "Injectable" | "NgModule") {
                continue;
            }
            let metadata =
                decorator_args(decorator).into_iter().map(unparen).find(|a| a.kind() == OBJECT_EXPR);
            out.push(Decorated { class, kind: name, metadata });
        }
    }
    out
}

/// The members of a class body with a decorator of the given name, with the decorator.
pub(super) fn decorated_members<'a>(
    body: SyntaxNode<'a>,
    name: &str,
) -> Vec<(SyntaxNode<'a>, SyntaxNode<'a>)> {
    body.children()
        .filter_map(|m| {
            let decorator =
                m.children().find(|d| d.kind() == DECORATOR && decorator_name(*d) == Some(name))?;
            Some((m, decorator))
        })
        .collect()
}
