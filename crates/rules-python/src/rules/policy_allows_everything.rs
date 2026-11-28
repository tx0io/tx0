use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DICT_ENTRY, DICT_EXPR, LIST_EXPR, STRING_LIT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::api::{Args, calls_named};
use crate::syntax::{string_value, unparen};

use super::info;

/// A statement with `"Action": "*"` grants all permissions, `"Resource": "*"` applies them to
/// every resource of the account, and `"Principal": "*"` or `AnyPrincipal()` grants them to
/// anyone. Checked are policy documents written as dict displays with `"Effect": "Allow"`,
/// and `aws_iam.PolicyStatement` and principals in AWS CDK code.
pub(crate) struct PolicyAllowsEverything(RuleInfo);

impl PolicyAllowsEverything {
    pub(crate) fn new() -> Self {
        Self(info(
            "policy-allows-everything",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "an IAM policy statement allows every action, every resource or every principal with `*`",
        ))
    }
}

impl Default for PolicyAllowsEverything {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PolicyAllowsEverything {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains('*') && !text.contains("AnyPrincipal") && !text.contains("StarPrincipal") {
            return;
        }
        if text.contains("Effect") {
            for dict in cx.nodes_of(DICT_EXPR) {
                let entries: Vec<(Vec<u8>, SyntaxNode<'_>)> = dict
                    .children()
                    .filter(|e| e.kind() == DICT_ENTRY)
                    .filter_map(|e| {
                        let mut parts = e.children();
                        let key = string_value(parts.next()?)?.value;
                        Some((key, parts.next()?))
                    })
                    .collect();
                let allow = entries
                    .iter()
                    .any(|(k, v)| k == b"Effect" && string_value(*v).is_some_and(|s| s.value == b"Allow"));
                if !allow {
                    continue;
                }
                for (key, value) in &entries {
                    let what = match key.as_slice() {
                        b"Action" => "every action",
                        b"Resource" => "every resource",
                        b"Principal" => "everyone",
                        _ => continue,
                    };
                    if star(*value)
                        || key == b"Principal"
                            && value.kind() == DICT_EXPR
                            && value.children().any(|e| e.children().nth(1).is_some_and(star))
                    {
                        cx.report(*value, format!("this policy statement allows {what}")).emit();
                    }
                }
            }
        }
        if !text.contains("aws_iam") {
            return;
        }
        let mut scopes = None;
        let names = [
            "aws_cdk.aws_iam.PolicyStatement",
            "aws_cdk.aws_iam.AnyPrincipal",
            "aws_cdk.aws_iam.StarPrincipal",
        ];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            if !name.ends_with("PolicyStatement") {
                cx.report(call, "this principal stands for everyone").emit();
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            if args.keyword("effect").is_some_and(|e| e.text().ends_with(b"DENY")) {
                continue;
            }
            for (key, what) in [("actions", "every action"), ("resources", "every resource")] {
                if let Some(list) = args.keyword(key).filter(|v| star(*v)) {
                    cx.report(list, format!("this policy statement allows {what}")).emit();
                }
            }
        }
    }
}

/// Whether a value is `"*"` or a list that holds `"*"`.
fn star(value: SyntaxNode<'_>) -> bool {
    let value = unparen(value);
    let is_star =
        |v: SyntaxNode<'_>| v.kind() == STRING_LIT && string_value(v).is_some_and(|s| s.value == b"*");
    is_star(value) || value.kind() == LIST_EXPR && value.children().any(is_star)
}
