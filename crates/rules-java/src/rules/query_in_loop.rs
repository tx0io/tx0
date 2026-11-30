use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{DO_STMT, FOR_STMT, FOREACH_STMT, LAMBDA_EXPR, METHOD_CALL, WHILE_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl;
use crate::scope::{Scopes, VarKind};
use crate::syntax::{Call, is_body, unparen};

/// A loop that asks a repository for one row per element sends one query per element:
/// `for (Order o : orders) { customers.findById(o.getCustomerId()); }` makes a round trip to
/// the database for every order, the pattern known as N+1 queries. It is fast on a test
/// database with ten rows and slow in production with ten thousand. One query for all
/// elements, such as `findAllById(ids)`, a join, or a fetch join in the first query, does
/// the same work in one round trip.
///
/// Reported, in a file that imports Spring, JPA or `MyBatis`, is a call of a method whose
/// name starts with `find`, `get`, `select`, `query`, `load`, `count`, `exists` or `fetch`
/// on a field whose type is named `...Repository`, `...Dao` or `...Mapper` (but not a mapper
/// of objects such as Jackson's `ObjectMapper`), in the body of a loop over the elements of a collection (`for (x : xs)`) or of a lambda passed
/// to `forEach`, within the same method. Calls that return a lazy reference without a query,
/// such as `getReferenceById`, are left alone, and so are counting `for`, `while` and `do`
/// loops, which usually walk up parents or page through results on purpose, and test code.
pub(crate) struct QueryInLoop(RuleInfo);

impl QueryInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "query-in-loop",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a loop queries a repository once per element, so the database is asked once per row instead of once",
        ))
    }
}

impl Default for QueryInLoop {
    fn default() -> Self {
        Self::new()
    }
}

const PACKAGES: [&str; 5] =
    ["org.springframework", "jakarta.persistence", "javax.persistence", "org.apache.ibatis", "com.baomidou"];
const READS: [&str; 8] = ["find", "get", "select", "query", "load", "count", "exists", "fetch"];
const STORES: [&[u8]; 3] = [b"Repository", b"Dao", b"Mapper"];
/// Mappers that convert objects rather than query a database.
const NOT_STORES: [&[u8]; 7] =
    [b"ObjectMapper", b"JsonMapper", b"XmlMapper", b"YAMLMapper", b"CsvMapper", b"ModelMapper", b"RowMapper"];
/// Repository methods that return a lazy reference without a query.
const PROXIES: [&str; 3] = ["getReferenceById", "getOne", "getReference"];

impl Rule for QueryInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL]).text(&["Repository", "Dao", "Mapper"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || !PACKAGES.iter().any(|p| super::support::imports_from(cx, p)) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for node in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(node) else { continue };
            let name = call.name.text();
            if !READS.iter().any(|r| name.starts_with(r.as_bytes())) {
                continue;
            }
            let Some(var) = call.receiver.map(unparen).and_then(|r| scopes.variable_of(r)) else { continue };
            if var.kind != VarKind::Field {
                continue;
            }
            let store = var.ty.and_then(decl::simple_name).is_some_and(|t| {
                STORES.iter().any(|s| t.ends_with(s)) && !NOT_STORES.iter().any(|s| t.ends_with(s))
            });
            if PROXIES.iter().any(|p| call.named(p)) {
                continue;
            }
            if store && let Some(per) = repeated_by(node) {
                found.push((node, per));
            }
        }
        for (node, per) in found {
            cx.report(node, "this query runs once for every element of the loop")
                .label(per, "repeated by this loop")
                .note("load what the loop needs in one query, such as `findAllById`, a join or a fetch join")
                .emit();
        }
    }
}

/// The loop, or the `forEach` call, that runs a node once per element, within the same body.
fn repeated_by(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut child = node;
    for ancestor in node.ancestors() {
        let kind = ancestor.kind();
        if kind == FOREACH_STMT {
            // The last child is the body; the header runs once or is the condition.
            return (ancestor.children().last() == Some(child)).then_some(ancestor);
        }
        if [FOR_STMT, WHILE_STMT, DO_STMT].contains(&kind) {
            // Often a walk up a chain of parents or over pages, which is meant to query each time.
            return None;
        }
        if kind == LAMBDA_EXPR {
            let call = ancestor.parent().and_then(SyntaxNode::parent).filter(|c| c.kind() == METHOD_CALL)?;
            return Call::of(call).filter(|c| c.named("forEach")).map(|_| call);
        }
        if is_body(ancestor) {
            return None;
        }
        child = ancestor;
    }
    None
}
