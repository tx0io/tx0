use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, CALL_EXPR, NAME, WITH_ITEM};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{has_unpacked_keywords, keyword, method_call};
use crate::scope::{Scopes, Target};

use super::info;

/// Members of a tar archive may have names such as `../../etc/cron.d/x` or be links to
/// anywhere, and `extractall` writes them where they point unless a `filter` says otherwise.
/// `filter="data"`, available since Python 3.12 and in security updates of older versions,
/// refuses such members. Reported are `extractall` and `extract` calls without `filter` on
/// names that `tarfile.open` was assigned to, directly or by `with`, and
/// `shutil.unpack_archive` without `filter`.
pub(crate) struct TarExtractWithoutFilter(RuleInfo);

impl TarExtractWithoutFilter {
    pub(crate) fn new() -> Self {
        Self(info(
            "tar-extract-without-filter",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-22"],
            "a tar archive is extracted without a `filter`, so its members can write outside the target directory",
        ))
    }
}

impl Default for TarExtractWithoutFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TarExtractWithoutFilter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child() else { continue };
            let text = callee.text();
            if !(text.ends_with(b"extractall")
                || text.ends_with(b"extract")
                || text.ends_with(b"unpack_archive"))
            {
                continue;
            }
            if keyword(call, b"filter").is_some() || has_unpacked_keywords(call) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if let Some((receiver, method)) = method_call(call)
                && (method == b"extractall" || method == b"extract")
                && receiver.kind() == NAME
                && opened_by_tarfile(scopes, receiver)
            {
                cx.report(
                    call,
                    "this archive is extracted without `filter`, so a member can write outside the target",
                )
                .emit();
                continue;
            }
            if call.first_child().is_some_and(|c| c.text().ends_with(b"unpack_archive"))
                && crate::api::callee(scopes, call).as_deref() == Some("shutil.unpack_archive")
            {
                cx.report(
                    call,
                    "this archive is extracted without `filter`, so a member can write outside the target",
                )
                .emit();
            }
        }
    }
}

/// Whether every binding of a name assigns it the result of `tarfile.open`.
fn opened_by_tarfile(scopes: &Scopes<'_>, name: tx0_syntax::SyntaxNode<'_>) -> bool {
    let Target::Variable(var) = scopes.resolve(name) else { return false };
    let mut any = false;
    for binding in scopes.bindings(var) {
        let value = match binding.node.kind() {
            k if k == ASSIGN_STMT => binding.node.children().last(),
            k if k == WITH_ITEM => binding.node.first_child(),
            _ => return false,
        };
        let Some(value) = value.filter(|v| v.kind() == CALL_EXPR) else { return false };
        if !matches!(
            crate::api::callee(scopes, value).as_deref(),
            Some("tarfile.open" | "tarfile.TarFile.open" | "tarfile.TarFile")
        ) {
            return false;
        }
        any = true;
    }
    any
}
