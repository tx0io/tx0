use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, FALSE_KW, KEYWORD_ARG, LITERAL};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{arguments, callee, has_unpacked_keywords, keyword};
use crate::scope::Scopes;

use super::info;

/// `lxml` resolves the entities a document declares unless its parser is made with
/// `resolve_entities=False`. A document from outside can then make the parser read local
/// files into the result, or expand nested entities until memory runs out. Reported are
/// `lxml.etree.XMLParser(...)` calls without `resolve_entities=False`, and `parse`,
/// `fromstring` and `XML` from `lxml.etree` called without a parser.
pub(crate) struct LxmlEntityExpansion(RuleInfo);

impl LxmlEntityExpansion {
    pub(crate) fn new() -> Self {
        Self(info(
            "lxml-entity-expansion",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-611"],
            "XML is parsed with `lxml` in a way that expands entities from the document",
        ))
    }
}

impl Default for LxmlEntityExpansion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LxmlEntityExpansion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if call.first_child().is_none_or(|c| {
                !matches!(
                    c.last_token().map(tx0_syntax::SyntaxToken::text),
                    Some(b"XMLParser" | b"parse" | b"fromstring" | b"XML")
                )
            }) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(path) = callee(scopes, call) else { continue };
            if has_unpacked_keywords(call) {
                continue;
            }
            let message = match path.as_str() {
                "lxml.etree.XMLParser" => {
                    let off = keyword(call, b"resolve_entities").is_some_and(|v| {
                        v.kind() != LITERAL || v.first_token().is_some_and(|t| t.kind() == FALSE_KW)
                    });
                    if off {
                        continue;
                    }
                    "this parser expands the entities a document declares; pass `resolve_entities=False`"
                }
                "lxml.etree.parse" | "lxml.etree.fromstring" | "lxml.etree.XML" => {
                    let positional = arguments(call).iter().filter(|a| a.kind() != KEYWORD_ARG).count();
                    if positional >= 2 || keyword(call, b"parser").is_some() {
                        continue;
                    }
                    "the default parser of `lxml` expands the entities a document declares"
                }
                _ => continue,
            };
            cx.report(call, message).emit();
        }
    }
}
