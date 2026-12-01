use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CALL_EXPR, NAME_REF, NEW_EXPR, OBJECT_EXPR, SPREAD_ELEMENT};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `User.create(req.body)`, `User.findByIdAndUpdate(id, req.body)`: the whole body of the
/// request becomes the record, so a client that adds `"role": "admin"` or `"verified":
/// true` to the form sets fields it was never meant to touch (CWE-915). Picking the fields
/// one by one, or validating the body against a schema that lists them, keeps the others
/// out.
///
/// Reported, in files that use Mongoose, Sequelize, Prisma, `TypeORM` or Knex, are
/// `req.body` (also of `request` and `ctx.request`, or a `const` that holds it) as it is or
/// spread into an object literal, when it is the record of `create`, `build`, `insert` or
/// `insertMany`, the changes of `updateOne`, `updateMany`, `findOneAndUpdate`,
/// `findByIdAndUpdate` or `update`, the `data` of a Prisma call, or the argument of
/// `new` on a capitalized name. Test files are left alone.
pub(crate) struct MassAssignmentFromRequestBody(RuleInfo);

impl MassAssignmentFromRequestBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "mass-assignment-from-request-body",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-915"],
            "a database record is created or updated from the whole body of a request",
        ))
    }
}

impl Default for MassAssignmentFromRequestBody {
    fn default() -> Self {
        Self::new()
    }
}

const LIBRARIES: &[&str] = &["mongoose", "sequelize", "prisma", "typeorm", "knex"];

/// Whether an expression is the whole body of a request, or an object literal that spreads
/// it.
fn whole_body<'a>(scopes: &Scopes<'_>, expr: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let expr = unparen(expr);
    if expr.kind() == OBJECT_EXPR {
        return expr
            .children()
            .filter(|m| m.kind() == SPREAD_ELEMENT)
            .find(|s| s.first_child().is_some_and(|v| body_itself(scopes, v)));
    }
    body_itself(scopes, expr).then_some(expr)
}

fn body_itself(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == NAME_REF {
        return calls::single_value(scopes, expr).is_some_and(|v| body_itself(scopes, v));
    }
    calls::path(expr).is_some_and(|p| {
        p == [&b"req"[..], b"body"]
            || p == [&b"request"[..], b"body"]
            || p == [&b"ctx"[..], b"request", b"body"]
    })
}

impl Rule for MassAssignmentFromRequestBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR, NEW_EXPR]).text(LIBRARIES)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || !LIBRARIES.iter().any(|l| cx.text_has(l)) || !cx.text_has("body") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        let methods = [
            "create",
            "build",
            "insert",
            "insertMany",
            "updateOne",
            "updateMany",
            "findOneAndUpdate",
            "findByIdAndUpdate",
            "update",
            "upsert",
        ];
        for call in calls::named(cx, &methods) {
            let args = calls::args(call);
            if call.kind() == NEW_EXPR || calls::receiver(call).is_none() {
                continue;
            }
            let method = calls::name(call).unwrap_or_default();
            let positions: &[usize] = match method {
                b"updateOne" | b"updateMany" | b"findOneAndUpdate" | b"findByIdAndUpdate" => &[1],
                b"update" => &[0, 1],
                _ => &[0],
            };
            for &i in positions {
                let Some(arg) = args.get(i).copied() else { continue };
                if let Some(body) = whole_body(&scopes, arg) {
                    found.push(body);
                } else if let Some(data) = calls::property(arg, "data")
                    && let Some(body) = whole_body(&scopes, data)
                {
                    found.push(body);
                }
            }
        }
        for new in cx.nodes_of(NEW_EXPR) {
            let capitalized = calls::callee(new)
                .filter(|c| c.kind() == NAME_REF)
                .is_some_and(|c| c.text().first().is_some_and(u8::is_ascii_uppercase));
            if capitalized && let Some(body) = calls::args(new).first().and_then(|a| whole_body(&scopes, *a))
            {
                found.push(body);
            }
        }
        for body in found {
            cx.report(
                body,
                "the whole request body goes into the record, so a client can set any field, such as a role",
            )
            .note("pick the fields the client may set, or validate the body against a schema that lists them")
            .emit();
        }
    }
}
