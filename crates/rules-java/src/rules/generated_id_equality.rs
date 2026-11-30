use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BINARY_EXPR, CLASS_DECL, FIELD_ACCESS, FIELD_DECL, LITERAL, METHOD_CALL, METHOD_DECL, NAME_REF, NULL_KW,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::{annotation_means, annotations_named};
use super::info;
use crate::decl;
use crate::syntax::{Call, operation, unparen};

/// The id of an entity with `@GeneratedValue` is `null` until the entity is saved and set
/// when it is. `equals` that compares such ids without a test for `null` finds any two new
/// entities equal, so a `Set` keeps only one of them, or it throws when the id is missing;
/// a `hashCode` computed from the id changes when the entity is saved, so a hashed
/// collection that held it before no longer finds it.
///
/// Reported, in an `@Entity` class with a field annotated `@GeneratedValue`, is an
/// `equals` that reads that id (directly or through its getter) without comparing it with
/// `null`, and a `hashCode` that reads it.
pub(crate) struct GeneratedIdEquality(RuleInfo);

impl GeneratedIdEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "generated-id-equality",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a JPA entity compares or hashes a generated id that is null before saving, so new entities collide or get lost in sets",
        ))
    }
}

impl Default for GeneratedIdEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GeneratedIdEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL]).tokens(&["GeneratedValue"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "jakarta.persistence")
            && !super::support::imports_from(cx, "javax.persistence")
        {
            return;
        }
        let scopes = crate::scope::Scopes::of(cx);
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !annotations_named(class, &["Entity"])
                .into_iter()
                .any(|a| annotation_means(&scopes, a, &ENTITY))
            {
                continue;
            }
            let ids: Vec<Vec<u8>> = decl::members(class)
                .filter(|m| m.kind() == FIELD_DECL && !annotations_named(*m, &["GeneratedValue"]).is_empty())
                .flat_map(|f| f.children().filter(|d| d.kind() == tx0_java::kind::DECLARATOR))
                .filter_map(|d| decl::name(d).map(<[u8]>::to_vec))
                .collect();
            if ids.is_empty() {
                continue;
            }
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                let Some(body) = decl::body(method) else { continue };
                let equals = decl::is_method(method, "equals", 1);
                if !equals && !decl::is_method(method, "hashCode", 0) {
                    continue;
                }
                for id in &ids {
                    let Some(first) = body.descendants().find(|d| reads(*d, id)) else { continue };
                    if equals && body.descendants().any(|d| null_test(d, id)) {
                        continue;
                    }
                    found.push((
                        method.child(tx0_java::kind::NAME).unwrap_or(method),
                        first,
                        equals,
                        id.clone(),
                    ));
                    break;
                }
            }
        }
        for (name, first, equals, id) in found {
            let id = String::from_utf8_lossy(&id).into_owned();
            let message = if equals {
                format!(
                    "`equals` compares the generated `{id}` without checking that it is set, so two unsaved entities are equal"
                )
            } else {
                format!("`hashCode` uses the generated `{id}`, which changes when the entity is saved")
            };
            cx.report(name, message).label(first, "read here").emit();
        }
    }
}

/// The entity annotation of the two persistence packages.
const ENTITY: [&str; 2] = ["jakarta.persistence.Entity", "javax.persistence.Entity"];

/// Whether a node reads the field `id`: by name, as `x.id`, or through `getId()`.
fn reads(node: SyntaxNode<'_>, id: &[u8]) -> bool {
    let kind = node.kind();
    if kind == NAME_REF || kind == FIELD_ACCESS {
        return node.last_token().is_some_and(|t| t.text() == id);
    }
    if kind == METHOD_CALL {
        return Call::of(node).is_some_and(|c| c.arg_count() == 0 && is_getter(c.name.text(), id));
    }
    false
}

/// Whether `name` is the getter of the field `id`, as `getId` for `id`.
fn is_getter(name: &[u8], id: &[u8]) -> bool {
    name.strip_prefix(b"get").is_some_and(|rest| {
        rest.len() == id.len()
            && rest.first().zip(id.first()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
            && rest[1..] == id[1..]
    })
}

/// Whether a node tests the id for null: `id == null`, `id != null`, or a call such as
/// `Objects.nonNull(id)` or `isNew()`.
fn null_test(node: SyntaxNode<'_>, id: &[u8]) -> bool {
    if node.kind() == BINARY_EXPR {
        let Some(op) = operation(node) else { return false };
        if op.operator != "==" && op.operator != "!=" {
            return false;
        }
        let is_null = |n: SyntaxNode<'_>| {
            unparen(n).kind() == LITERAL && unparen(n).first_token().is_some_and(|t| t.kind() == NULL_KW)
        };
        return (is_null(op.right) && reads(unparen(op.left), id))
            || (is_null(op.left) && reads(unparen(op.right), id));
    }
    if node.kind() == METHOD_CALL {
        return Call::of(node).is_some_and(|c| {
            ((c.named("nonNull") || c.named("isNull")) && c.arguments().any(|a| reads(unparen(a), id)))
                || c.named("isNew")
                || c.named("isPersisted")
        });
    }
    false
}
