use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BINDING_ELEMENT, CALL_EXPR, DECLARATOR, NAME, OBJECT_EXPR, OBJECT_PATTERN, PROPERTY, SHORTHAND_PROPERTY,
};

use super::{calls, info};
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::unparen;

/// `User.findOne({ email: req.body.email, password: req.body.password })`: a JSON body or
/// a query string parsed into objects can carry an object where a string was expected,
/// such as `{ "$ne": null }`. MongoDB reads it as an operator, so the filter matches any
/// user and the password check passes without a password (CWE-943). Converting the value,
/// as with `String(req.body.email)`, or validating it against a schema first keeps it a
/// value.
///
/// Reported are filters of the MongoDB and Mongoose query methods (`find`, `findOne`,
/// `findOneAndUpdate`, `findOneAndDelete`, `findOneAndReplace`, `updateOne`, `updateMany`,
/// `deleteOne`, `deleteMany`, `replaceOne`, `countDocuments` and `exists`) that are
/// `req.body` or `req.query` as a whole, or an object literal with a property whose value
/// is a member of one of them as it is, directly or through a `const` that holds it, as
/// `const { email } = req.body`, in files that mention `mongoose` or `mongodb`.
/// Test files are left alone.
pub(crate) struct NosqlOperatorFromRequest(RuleInfo);

impl NosqlOperatorFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "nosql-operator-from-request",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-943"],
            "a database filter takes a request value as it is, which can carry query operators",
        ))
    }
}

impl Default for NosqlOperatorFromRequest {
    fn default() -> Self {
        Self::new()
    }
}

const METHODS: &[&str] = &[
    "find",
    "findOne",
    "findOneAndUpdate",
    "findOneAndDelete",
    "findOneAndReplace",
    "updateOne",
    "updateMany",
    "deleteOne",
    "deleteMany",
    "replaceOne",
    "countDocuments",
    "exists",
];

impl Rule for NosqlOperatorFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["mongoose", "mongodb"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || (!cx.text_has("mongoose") && !cx.text_has("mongodb")) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in calls::named(cx, METHODS) {
            if call.kind() != CALL_EXPR || calls::receiver(call).is_none() {
                continue;
            }
            let Some(filter) = calls::args(call).first().map(|a| unparen(*a)) else { continue };
            if request_part(filter, 0) {
                found.push(filter);
                continue;
            }
            if filter.kind() != OBJECT_EXPR {
                continue;
            }
            for property in filter.children() {
                if property.kind() == PROPERTY
                    && let Some(value) = property.children().last().map(unparen)
                    && (request_part(value, 1) || request_local(&scopes, value, value.text()))
                {
                    found.push(value);
                } else if property.kind() == SHORTHAND_PROPERTY
                    && request_local(&scopes, property, property.text())
                {
                    found.push(property);
                }
            }
        }
        for value in found {
            cx.report(
                value,
                "this request value goes into the filter as it is, so an object in it acts as an operator",
            )
            .note("convert it to the expected type, as with `String(...)`, or validate the body first")
            .emit();
        }
    }
}

/// Whether an expression is `req.body` or `req.query` (also of `request`) followed by
/// exactly `members` more member names.
fn request_part(expr: SyntaxNode<'_>, members: usize) -> bool {
    let Some(path) = calls::path(expr) else { return false };
    path.len() == 2 + members
        && matches!(path[0], b"req" | b"request")
        && matches!(path[1], b"body" | b"query")
}

/// Whether the name `name`, written at `node`, is a `const` that holds a field of
/// `req.body` or `req.query` as it is: `const email = req.body.email` or
/// `const { email } = req.body`.
fn request_local(scopes: &Scopes<'_>, node: tx0_syntax::SyntaxNode<'_>, name: &[u8]) -> bool {
    if node.kind() != tx0_ts::kind::NAME_REF && node.kind() != SHORTHAND_PROPERTY {
        return false;
    }
    let Target::Variable(var) = scopes.resolve_name_at(node, name) else { return false };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return false };
    if binding.kind != BindingKind::Const || binding.node.kind() != DECLARATOR {
        return false;
    }
    let Some(pattern) = binding.node.first_child() else { return false };
    let Some(init) = binding.node.children().last().map(unparen) else { return false };
    if pattern.kind() == NAME {
        return request_part(init, 1);
    }
    // Only a field taken directly from the body, not from a nested pattern or a rest.
    let element = binding.name.parent().ancestors().find(|a| a.kind() == BINDING_ELEMENT);
    pattern.kind() == OBJECT_PATTERN
        && element.is_some_and(|e| e.parent() == Some(pattern) && !e.text().starts_with(b"..."))
        && request_part(init, 0)
}
