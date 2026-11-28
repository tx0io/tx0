use tx0_c::kind::{ENDIF_DIRECTIVE, IF_DIRECTIVE, IFDEF_DIRECTIVE, IFNDEF_DIRECTIVE};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info_with;

/// `#if`, `#ifdef` and `#ifndef` nested inside each other multiply the configurations
/// a reader has to keep apart, and code deep inside them is compiled in few of them, so
/// errors there go unnoticed. A file's include guard counts as a level. The first
/// conditional deeper than the parameter `max`, 4 by default, is reported, once per group
/// at the top level.
pub(crate) struct ConditionalDirectiveDepth(RuleInfo);

impl ConditionalDirectiveDepth {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "conditional-directive-depth",
            Tier::Strict,
            &["maintainability"],
            "conditional directives are nested deeper than the configured maximum",
            &[("max", 4, "the deepest nesting of `#if` groups allowed")],
        ))
    }
}

impl Default for ConditionalDirectiveDepth {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionalDirectiveDepth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let mut directives: Vec<SyntaxNode<'_>> = Vec::new();
        for kind in [IF_DIRECTIVE, IFDEF_DIRECTIVE, IFNDEF_DIRECTIVE, ENDIF_DIRECTIVE] {
            directives.extend(cx.nodes_of(kind));
        }
        directives.sort_by_key(|d| d.text_range().start);
        let mut depth = 0i64;
        let mut reported = false;
        let mut found = Vec::new();
        for directive in directives {
            if directive.kind() == ENDIF_DIRECTIVE {
                depth = (depth - 1).max(0);
                if depth == 0 {
                    reported = false;
                }
                continue;
            }
            depth += 1;
            if depth > max && !reported {
                reported = true;
                found.push(directive);
            }
        }
        for directive in found {
            cx.report(directive, format!("conditional directives are nested more than {max} deep here"))
                .note("move the variants into separate files or functions, or test one combined macro")
                .emit();
        }
    }
}
