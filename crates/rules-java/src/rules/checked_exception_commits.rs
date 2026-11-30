use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, CLASS_TYPE, METHOD_DECL, PUBLIC_KW, THROWS_CLAUSE};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::{annotation_means, annotation_value, annotations_named};
use super::info;
use crate::decl;
use crate::scope::Scopes;

/// Spring's `@Transactional` rolls back when an unchecked exception or an `Error` leaves the
/// method, and commits for a checked exception unless `rollbackFor` names it. A method that
/// declares `throws IOException` and fails with it halfway therefore commits the changes
/// made before the failure, which the caller, seeing an exception, takes for undone.
///
/// Reported is a checked exception in the `throws` clause of a method that Spring's
/// `@Transactional` covers, on the method or, for a public method, on its class, when
/// neither annotation sets `rollbackFor`, `rollbackForClassName`, `noRollbackFor` or
/// `noRollbackForClassName`. Checked means `Exception`, `Throwable` or a checked exception
/// of the JDK named in the rule, or a class of this file that extends one of them. Test
/// files are left alone, since Spring rolls back the transaction of a test in any case.
pub(crate) struct CheckedExceptionCommits(RuleInfo);

impl CheckedExceptionCommits {
    pub(crate) fn new() -> Self {
        Self(info(
            "checked-exception-commits",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a transactional method declares a checked exception, on which Spring commits the transaction unless `rollbackFor` names it",
        ))
    }
}

impl Default for CheckedExceptionCommits {
    fn default() -> Self {
        Self::new()
    }
}

const TRANSACTIONAL: [&str; 1] = ["org.springframework.transaction.annotation.Transactional"];

const ROLLBACK_SETTINGS: [&str; 4] =
    ["rollbackFor", "rollbackForClassName", "noRollbackFor", "noRollbackForClassName"];

/// Checked exceptions of the JDK, by simple name.
const CHECKED: [&[u8]; 17] = [
    b"Exception",
    b"Throwable",
    b"IOException",
    b"FileNotFoundException",
    b"SQLException",
    b"InterruptedException",
    b"ExecutionException",
    b"TimeoutException",
    b"GeneralSecurityException",
    b"URISyntaxException",
    b"ParseException",
    b"ClassNotFoundException",
    b"ReflectiveOperationException",
    b"CloneNotSupportedException",
    b"MalformedURLException",
    b"JAXBException",
    b"MessagingException",
];

impl Rule for CheckedExceptionCommits {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[THROWS_CLAUSE]).tokens(&["Transactional"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let scopes = Scopes::of(cx);
        let own_checked: Vec<&[u8]> = cx
            .nodes_of(CLASS_DECL)
            .filter(|c| {
                decl::supertypes(*c).any(|t| decl::simple_name(t).is_some_and(|n| CHECKED.contains(&n)))
            })
            .filter_map(decl::name)
            .collect();
        let transactional = |node| transactional(&scopes, node);
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(throws) = method.child(THROWS_CLAUSE) else { continue };
            let class = decl::owner_type(method);
            let on_method = transactional(method);
            let on_class = class.filter(|_| decl::has_modifier(method, PUBLIC_KW)).and_then(transactional);
            let Some(applied) = on_method.or(on_class) else { continue };
            let settles = |a: Option<SyntaxNode<'_>>| {
                a.is_some_and(|a| ROLLBACK_SETTINGS.iter().any(|s| annotation_value(a, s).is_some()))
            };
            if settles(on_method) || settles(class.and_then(transactional)) {
                continue;
            }
            for ty in throws.children().filter(|t| t.kind() == CLASS_TYPE) {
                let Some(name) = decl::simple_name(ty) else { continue };
                if CHECKED.contains(&name) || own_checked.contains(&name) {
                    found.push((ty, applied));
                    break;
                }
            }
        }
        for (ty, applied) in found {
            let name = String::from_utf8_lossy(ty.text()).into_owned();
            cx.report(ty, format!("Spring commits the transaction when this checked `{name}` is thrown, keeping the changes made before it"))
                .label(applied, "rolls back only for unchecked exceptions by default")
                .note("add `rollbackFor` with the exceptions that should undo the transaction")
                .emit();
        }
    }
}

/// The `@Transactional` of Spring on a declaration, if any.
fn transactional<'a>(scopes: &Scopes<'_>, node: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    annotations_named(node, &["Transactional"])
        .into_iter()
        .find(|a| annotation_means(scopes, *a, &TRANSACTIONAL))
}
