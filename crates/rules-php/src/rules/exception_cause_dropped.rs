use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{FUNCTIONS, variable_name};

rule! {
    /// `catch (PDOException $e) { throw new StorageException('save failed'); }`: the new
    /// exception does not carry the caught one, so the original message and stack trace
    /// are lost and the log shows only where it was translated. Pass the caught exception
    /// as `previous`, as `new StorageException('save failed', 0, $e)`.
    ExceptionCauseDropped,
    "exception-cause-dropped",
    Recommended,
    Warning,
    ["smell"],
    "a `catch` throws a new exception without the caught one",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("catch") {
        return;
    }
    let mut found = Vec::new();
    for clause in cx.nodes_of(CATCH_CLAUSE) {
        let Some(caught) = clause.child(VARIABLE).and_then(variable_name) else { continue };
        let Some(body) = clause.child(BLOCK) else { continue };
        for throw in body.descendants().filter(|d| d.kind() == THROW_EXPR) {
            if throw
                .ancestors()
                .take_while(|a| *a != body)
                .any(|a| FUNCTIONS.contains(&a.kind()) || a.kind() == CATCH_CLAUSE)
            {
                continue;
            }
            let Some(new) = throw.first_child().filter(|n| n.kind() == NEW_EXPR) else { continue };
            let passes = new.descendants().any(|d| variable_name(d) == Some(caught));
            if !passes {
                found.push((new, caught.to_owned()));
            }
        }
    }
    for (new, caught) in found {
        cx.report(new, format!("the new exception drops the caught `${caught}`"))
            .note(format!("pass `${caught}` as the previous exception"))
            .emit();
    }
}
