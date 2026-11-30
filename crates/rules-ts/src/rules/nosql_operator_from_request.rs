use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CALL_EXPR, OBJECT_EXPR, PROPERTY};

use super::{calls, info};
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
/// is a member of one of them as it is, in files that mention `mongoose` or `mongodb`.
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
            for property in filter.children().filter(|p| p.kind() == PROPERTY) {
                if let Some(value) = property.children().last().map(unparen)
                    && request_part(value, 1)
                {
                    found.push(value);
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
