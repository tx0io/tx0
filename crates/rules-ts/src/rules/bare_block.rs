use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{
    BLOCK, CASE_CLAUSE, CLASS_DECL, CONST_KW, DEFAULT_CLAUSE, FUNCTION_DECL, LET_KW, MODULE_BLOCK,
    SOURCE_FILE, USING_KW, VAR_DECL,
};

use super::{info, shape};

/// A block that is not the body of a statement, as in `{ a(); b(); }` standing among other
/// statements, groups nothing: it does not change when or whether its statements run. In
/// JavaScript it may suggest a scope that `var` declarations do not have.
///
/// A block that declares something with `let`, `const`, `using`, `class` or `function`
/// creates a scope for it, which is a reason to write it, and is left alone; so is a block
/// with a label, which `break` can leave, and the body of a `case` clause. An empty block
/// is left to `empty-block`.
pub(crate) struct BareBlock(RuleInfo);

impl BareBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "bare-block",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a block stands inside another block without a reason",
        ))
    }
}

impl Default for BareBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BareBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BLOCK])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Where the parser had to recover, as around Flow annotations in a JavaScript file, an
        // object literal can be read as a block of labeled statements.
        if !cx.tree().errors().is_empty() {
            return;
        }
        for block in cx.nodes_of(BLOCK) {
            let Some(parent) = block.parent() else { continue };
            let kind = parent.kind();
            let in_list = [BLOCK, SOURCE_FILE, MODULE_BLOCK].contains(&kind)
                || ((kind == CASE_CLAUSE || kind == DEFAULT_CLAUSE)
                    && parent.children().nth(usize::from(kind == CASE_CLAUSE)) != Some(block));
            if !in_list || declares(block) || block.first_child().is_none() {
                continue;
            }
            let Some(brace) = block.first_token() else { continue };
            cx.report_span(
                shape::span_of(brace),
                crate::symbol(block),
                "this block groups statements without a reason",
            )
            .emit();
        }
    }
}

/// Whether a block declares a name scoped to it.
fn declares(block: tx0_syntax::SyntaxNode<'_>) -> bool {
    block.children().any(|statement| {
        let kind = statement.kind();
        kind == CLASS_DECL
            || kind == FUNCTION_DECL
            || (kind == VAR_DECL
                && statement.child_tokens().any(|t| [LET_KW, CONST_KW, USING_KW].contains(&t.kind())))
    })
}
