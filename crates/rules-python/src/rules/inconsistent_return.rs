use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSERT_STMT, BLOCK, CALL_EXPR, ELSE_CLAUSE, EXPR_STMT, IF_STMT, MATCH_STMT, RAISE_STMT, RETURN_STMT,
    TRY_STMT, WHILE_STMT, WITH_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Keyword, keyword_constant};
use crate::metrics::{Functions, name_of, name_span};

/// A function that returns a value on some paths and ends with a bare `return`, or by
/// falling off its end, on others: callers get `None` there, which the code does not say
/// it means. Writing `return None` where it is meant makes that a decision.
///
/// The end of a function is only taken as reachable when its last statement can
/// complete: an `if` without `else`, a loop that is not `while True`, a call, an
/// assignment, and the like. Functions whose last statement is a `raise`, a `return`,
/// a `try`, a `with` or a `match` are left alone, and so are generators.
pub(crate) struct InconsistentReturn(RuleInfo);

impl InconsistentReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "inconsistent-return",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a function returns a value on some paths and nothing on others",
        ))
    }
}

impl Default for InconsistentReturn {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether control can leave a statement at its end.
fn completes(stmt: SyntaxNode<'_>) -> Option<bool> {
    let kind = stmt.kind();
    if kind == RETURN_STMT || kind == RAISE_STMT {
        return Some(false);
    }
    if kind == ASSERT_STMT {
        // `assert False` never completes.
        return Some(stmt.first_child().and_then(keyword_constant) != Some(Keyword::False));
    }
    if kind == TRY_STMT || kind == WITH_STMT || kind == MATCH_STMT {
        return None;
    }
    if kind == WHILE_STMT {
        return Some(stmt.first_child().and_then(keyword_constant) != Some(Keyword::True));
    }
    if kind == IF_STMT {
        if stmt.child(ELSE_CLAUSE).is_none() {
            return Some(true);
        }
        let parts = crate::syntax::If::of(stmt)?;
        let blocks = parts.branches.iter().map(|(_, block)| *block).chain(parts.otherwise);
        let mut any = false;
        for block in blocks {
            match block.children().last().map(completes) {
                Some(Some(true)) => any = true,
                Some(None) | None => return None,
                Some(Some(false)) => {}
            }
        }
        return Some(any);
    }
    if kind == EXPR_STMT && stmt.first_child().is_some_and(|c| c.kind() == CALL_EXPR) {
        // A call may never return, as `sys.exit`, `os.abort` or `pytest.fail` do.
        let text = stmt.text();
        if [&b"exit"[..], b"abort", b"fail", b"raise"]
            .iter()
            .any(|word| text.windows(word.len()).any(|w| w == *word))
        {
            return None;
        }
    }
    Some(true)
}

impl Rule for InconsistentReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let functions = Functions::of(cx);
        for facts in functions.iter() {
            if facts.value_returns == 0 || facts.generator {
                continue;
            }
            let def = cx.tree().node(facts.def);
            let bare = facts.returns > facts.value_returns;
            let falls_off =
                def.child(BLOCK).and_then(|b| b.children().last()).and_then(completes).unwrap_or(false);
            if !bare && !falls_off {
                continue;
            }
            let name = name_of(def);
            let how = if bare { "a bare `return`" } else { "falling off its end" };
            cx.report_span(
                name_span(def),
                crate::symbol(def),
                format!("`{name}` returns a value on some paths and `None` by {how} on others"),
            )
            .note("write `return None` where `None` is meant")
            .emit();
        }
    }
}
