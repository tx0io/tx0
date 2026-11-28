use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BLOCK, CLASS_BODY, ENUM_BODY, SWITCH_LABEL};

use super::layout::{first_real_token, indent_at, starts_line, width};

/// Indentation is how a reader sees which statements belong together. A statement that
/// sits at another depth than its neighbours looks like it belongs elsewhere.
///
/// Within a block, class body or `case` group, every statement or member that starts a
/// line is compared with the first one: a different indentation is reported, and so is a
/// first one that is not indented deeper than the line holding the opening brace. Tabs
/// count as reaching the next multiple of eight columns.
pub(crate) struct InconsistentIndentation(RuleInfo);

impl InconsistentIndentation {
    pub(crate) fn new() -> Self {
        Self(info(
            "inconsistent-indentation",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a statement or member is indented differently from the others of its block, or no deeper than the line that opens the block",
        ))
    }
}

impl Default for InconsistentIndentation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InconsistentIndentation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text().as_bytes();
        let mut found = Vec::new();
        for kind in [BLOCK, CLASS_BODY, ENUM_BODY] {
            for body in cx.nodes_of(kind) {
                let owner = body
                    .parent()
                    .filter(|p| p.kind() != BLOCK && p.kind() != tx0_java::kind::SWITCH_GROUP)
                    .unwrap_or(body);
                let Some(owner_start) = first_real_token(owner) else { continue };
                let opener = width(indent_at(text, owner_start.text_range().start));
                let mut expected: Option<usize> = None;
                for child in body.children() {
                    if child.kind() == SWITCH_LABEL || child.kind() == tx0_syntax::SyntaxKind::ERROR {
                        continue;
                    }
                    let Some(first) = first_real_token(child) else { continue };
                    let start = first.text_range().start;
                    if !starts_line(text, start) {
                        continue;
                    }
                    let depth = width(indent_at(text, start));
                    match expected {
                        None => {
                            expected = Some(depth);
                            if depth <= opener {
                                found.push(child);
                            }
                        }
                        Some(want) if want != depth => found.push(child),
                        Some(_) => {}
                    }
                }
            }
        }
        found.sort_by_key(|n| n.id());
        found.dedup();
        for node in found {
            cx.report(node, "this is indented differently from the code around it").emit();
        }
    }
}
