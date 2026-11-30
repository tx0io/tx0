use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ASSIGN_EXPR, CLASS_BODY, CONSTRUCTOR_DECL, DECLARATOR, FIELD_ACCESS, FIELD_DECL, INITIALIZER,
    LAMBDA_EXPR, NAME_REF, STATIC_KW, THIS_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::{annotations_named, changes};
use super::info;
use crate::decl;
use crate::scope::{Scopes, VarKind};

/// A container such as Spring or a Jakarta CDI implementation fills a field annotated
/// `@Autowired`, `@Inject`, `@Resource`, `@Value` or `@PersistenceContext` only after the
/// object has been constructed. Code in the constructor, in an instance initializer or in
/// the initializer of another field runs before that, so it sees `null` (or zero) and fails
/// with a `NullPointerException`, or silently works with the missing value.
///
/// Reported is a read of such a field in a constructor, an instance initializer or a field
/// initializer of its own class, outside lambdas and nested classes, which run later, when
/// that code does not assign the field itself. A field with an initializer of its own holds
/// that value until the injection and is left alone.
pub(crate) struct InjectedFieldInConstructor(RuleInfo);

impl InjectedFieldInConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "injected-field-in-constructor",
            Tier::Strict,
            Level::Error,
            &["bug"],
            "a field that Spring or another container injects is read during construction, before the injection",
        ))
    }
}

impl Default for InjectedFieldInConstructor {
    fn default() -> Self {
        Self::new()
    }
}

const INJECTING: [&str; 6] =
    ["Autowired", "Inject", "Resource", "Value", "PersistenceContext", "PersistenceUnit"];

const PACKAGES: [&str; 7] = [
    "org.springframework",
    "javax.inject",
    "jakarta.inject",
    "javax.annotation",
    "jakarta.annotation",
    "javax.persistence",
    "jakarta.persistence",
];

impl Rule for InjectedFieldInConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_DECL]).text(&["Autowired", "Inject", "Resource", "Value", "Persistence"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !PACKAGES.iter().any(|p| super::support::imports_from(cx, p)) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            if var.kind != VarKind::Field || var.node.kind() != DECLARATOR {
                continue;
            }
            let Some(field) = var.node.parent().filter(|p| p.kind() == FIELD_DECL) else { continue };
            if decl::has_modifier(field, STATIC_KW)
                || annotations_named(field, &INJECTING).is_empty()
                || super::support::initializer(var.node).is_some()
            {
                continue;
            }
            let Some(owner) = var.owner else { continue };
            for token in scopes.references(var) {
                let expr = token.parent();
                let plain = expr.kind() == NAME_REF;
                let on_this = expr.kind() == FIELD_ACCESS
                    && expr.first_child().is_some_and(|c| c.kind() == THIS_EXPR && c.first_child().is_none());
                if !plain && !on_this {
                    continue;
                }
                let Some(member) = early_member(expr, owner) else { continue };
                if written(expr) || (member.kind() != FIELD_DECL && changes(&scopes, member, var)) {
                    continue;
                }
                found.push((expr, var.node, var.name.text()));
            }
        }
        for (expr, declared, name) in found {
            let name = String::from_utf8_lossy(name).into_owned();
            cx.report(expr, format!("`{name}` is injected after construction, so it is not set yet here"))
                .label(declared, "injected here")
                .note("take the value as a constructor parameter, or use it in a `@PostConstruct` method")
                .emit();
        }
    }
}

/// The constructor, instance initializer or instance field declaration of `owner` that
/// runs `expr` while the object is being constructed, if any.
fn early_member<'a>(expr: SyntaxNode<'a>, owner: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    for ancestor in expr.ancestors() {
        if ancestor.kind() == LAMBDA_EXPR {
            return None;
        }
        if ancestor.kind() == CLASS_BODY {
            if ancestor.parent() != Some(owner) {
                return None;
            }
            continue;
        }
        if let Some(body) = ancestor.parent().filter(|p| p.kind() == CLASS_BODY) {
            if body.parent() != Some(owner) {
                return None;
            }
            let kind = ancestor.kind();
            let early = kind == CONSTRUCTOR_DECL
                || (kind == INITIALIZER && ancestor.child_token(STATIC_KW).is_none())
                || (kind == FIELD_DECL && !decl::has_modifier(ancestor, STATIC_KW));
            return early.then_some(ancestor);
        }
    }
    None
}

/// Whether `expr` is the target of a plain assignment.
fn written(expr: SyntaxNode<'_>) -> bool {
    expr.parent().is_some_and(|p| {
        p.kind() == ASSIGN_EXPR
            && p.first_child() == Some(expr)
            && crate::syntax::operation(p).is_some_and(|op| op.operator == "=")
    })
}
