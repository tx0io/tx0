//! AWS policy documents, written with `jsonencode`, as a JSON heredoc, or as an
//! `aws_iam_policy_document` data source. Statements that allow every action on every
//! resource, that let a role be passed to any service, that allow by `NotAction`, or that
//! grant a resource to any principal give away more than they mean to (CWE-269, CWE-284;
//! the IAM documentation's guidance on least privilege).

use tx0_config::{Level, Tier};
use tx0_rule::Context;
use tx0_syntax::NodeId;

use super::{report_all, resources, rule, top_blocks};
use crate::syntax::Value;

pub(super) fn all() -> Vec<Box<dyn tx0_rule::Rule>> {
    vec![
        Box::new(AdminPolicy::new()),
        Box::new(ServiceWildcard::new()),
        Box::new(PassRoleAny::new()),
        Box::new(NotActionAllow::new()),
        Box::new(PublicPrincipal::new()),
    ]
}

/// A statement of a policy, with where to report about it. The flags are what the
/// statement says; they are independent of each other.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
struct Statement {
    at: NodeId,
    owner: String,
    allow: bool,
    actions: Vec<String>,
    not_actions: bool,
    resources: Vec<String>,
    any_principal: bool,
    conditioned: bool,
}

const POLICY_RESOURCES: &[&str] = &[
    "aws_iam_policy",
    "aws_iam_role_policy",
    "aws_iam_user_policy",
    "aws_iam_group_policy",
    "aws_s3_bucket_policy",
    "aws_sqs_queue_policy",
    "aws_sns_topic_policy",
    "aws_kms_key",
    "aws_ecr_repository_policy",
    "aws_iam_role",
];

fn from_value(statement: &Value, at: NodeId, owner: &str) -> Statement {
    let strings = |key: &str| statement.get(key).map(Value::strings).unwrap_or_default();
    let principal = statement.get("Principal");
    let any_principal = match principal {
        Some(Value::Str(s)) => s == "*",
        Some(object @ Value::Object(_)) => {
            object.get("AWS").is_some_and(|aws| aws.strings().iter().any(|s| s == "*"))
        }
        _ => false,
    };
    Statement {
        at,
        owner: owner.to_owned(),
        allow: statement.get("Effect").and_then(Value::as_str).is_none_or(|e| e == "Allow"),
        actions: strings("Action"),
        not_actions: statement.get("NotAction").is_some(),
        resources: strings("Resource"),
        any_principal,
        conditioned: statement.get("Condition").is_some(),
    }
}

fn statements(cx: &Context<'_>) -> Vec<Statement> {
    let mut out = Vec::new();
    for (block, kind, name) in resources(cx, POLICY_RESOURCES) {
        let owner = format!("`{kind}.{name}`");
        let mut policies = vec![("policy", block.get("policy"))];
        if kind == "aws_iam_role" {
            policies.clear();
            for inline in block.blocks("inline_policy") {
                policies.push(("policy", inline.get("policy")));
            }
        }
        for (_, expr) in policies {
            let Some(expr) = expr else { continue };
            let document = expr.value();
            let list = match document.get("Statement") {
                Some(Value::List(items)) => items.clone(),
                Some(single @ Value::Object(_)) => vec![single.clone()],
                _ => continue,
            };
            out.extend(list.iter().map(|s| from_value(s, expr.syntax().id(), &owner)));
        }
    }
    for (document, labels) in top_blocks(cx, "data") {
        if labels.first().map(String::as_str) != Some("aws_iam_policy_document") {
            continue;
        }
        let owner = format!("`data.aws_iam_policy_document.{}`", labels.get(1).map_or("", String::as_str));
        for statement in document.blocks("statement") {
            let any_principal = statement.blocks("principals").any(|p| {
                matches!(p.value("type").as_str(), Some("*" | "AWS"))
                    && p.value("identifiers").strings().iter().any(|i| i == "*")
            });
            out.push(Statement {
                at: statement.syntax().id(),
                owner: owner.clone(),
                allow: statement.value("effect").as_str().is_none_or(|e| e == "Allow"),
                actions: statement.value("actions").strings(),
                not_actions: statement.get("not_actions").is_some(),
                resources: statement.value("resources").strings(),
                any_principal,
                conditioned: statement.block("condition").is_some(),
            });
        }
    }
    out
}

fn report(cx: &mut Context<'_>, test: impl Fn(&Statement) -> Option<String>) {
    let found = statements(cx).iter().filter_map(|s| test(s).map(|m| (s.at, m))).collect();
    report_all(cx, found);
}

fn every_resource(s: &Statement) -> bool {
    s.resources.iter().any(|r| r == "*")
}

rule!(
    AdminPolicy,
    "aws-iam-admin-policy",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-269"],
    "A policy statement allows every action on every resource",
    |cx| report(cx, |s| {
        (s.allow && every_resource(s) && s.actions.iter().any(|a| a == "*" || a == "*:*"))
            .then(|| format!("{} allows `*` on `*`, which is full administrator access", s.owner))
    })
);

rule!(
    ServiceWildcard,
    "aws-iam-service-wildcard",
    Tier::Strict,
    Level::Note,
    &["security", "cwe-269"],
    "A policy statement allows every action of a service on every resource",
    |cx| report(cx, |s| {
        let action = s.actions.iter().find(|a| a.ends_with(":*") && *a != "*:*")?;
        (s.allow && every_resource(s)).then(|| format!("{} allows `{action}` on every resource", s.owner))
    })
);

rule!(
    PassRoleAny,
    "aws-iam-pass-role-any",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-269"],
    "A policy statement lets its holder pass any role to a service, and so gain that role's rights",
    |cx| report(cx, |s| {
        let passes = s.actions.iter().any(|a| a.eq_ignore_ascii_case("iam:PassRole") || a == "iam:*");
        (s.allow && passes && every_resource(s))
            .then(|| format!("{} allows `iam:PassRole` on every role", s.owner))
    })
);

rule!(
    NotActionAllow,
    "aws-iam-not-action-allow",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-269"],
    "A policy statement allows by `NotAction`, which grants every action not listed, new ones included",
    |cx| report(cx, |s| (s.allow && s.not_actions)
        .then(|| format!("{} allows everything except the listed actions", s.owner)))
);

rule!(
    PublicPrincipal,
    "aws-policy-public-principal",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-284"],
    "A resource policy grants access to any principal without a condition",
    |cx| report(cx, |s| {
        (s.allow && s.any_principal && !s.conditioned)
            .then(|| format!("{} grants access to anyone, any AWS account included", s.owner))
    })
);
