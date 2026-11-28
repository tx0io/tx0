use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, FOR_STMT, FUNCTION_DEF, WHILE_STMT};
use tx0_rule::{Context, Rule};

use crate::api::{Args, imports_from, method_call};

use super::info;

/// `list_objects_v2`, `scan`, `describe_instances` and other listing operations return at most
/// one page, usually up to 1000 items. Code that uses one call's result as the whole list
/// works in tests and silently drops data later. A paginator, or a loop over the continuation
/// token, reads every page. Calls inside a loop are left alone.
pub(crate) struct ListCallWithoutPagination(RuleInfo);

impl ListCallWithoutPagination {
    pub(crate) fn new() -> Self {
        Self(info(
            "list-call-without-pagination",
            Tier::Strict,
            Level::Note,
            &["bug"],
            "a boto3 listing call reads one page of results and passes no continuation token, so later pages are missed",
        ))
    }
}

impl Default for ListCallWithoutPagination {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ListCallWithoutPagination {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "boto3") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, method)) = method_call(call) else { continue };
            if !matches!(
                method,
                b"list_objects_v2"
                    | b"list_objects"
                    | b"scan"
                    | b"describe_instances"
                    | b"list_users"
                    | b"list_roles"
                    | b"list_functions"
                    | b"list_buckets_paginated"
                    | b"describe_log_groups"
                    | b"list_secrets"
            ) {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            let token = ["ContinuationToken", "Marker", "NextToken", "ExclusiveStartKey", "StartingToken"]
                .iter()
                .any(|k| args.keyword(k).is_some());
            let looped = call
                .ancestors()
                .take_while(|a| a.kind() != FUNCTION_DEF)
                .any(|a| a.kind() == WHILE_STMT || a.kind() == FOR_STMT);
            if !token && !looped && !args.unpacked {
                cx.report(call, "this reads only the first page of results").emit();
            }
        }
    }
}
