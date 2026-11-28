//! `disable-output-escaping="yes"` in an XSLT stylesheet. Text from the input goes into
//! the output as markup, so input that holds tags injects them (CWE-79).

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    XsltUnescapedOutput,
    "xslt-unescaped-output",
    Recommended,
    ["security", "cwe-79"],
    "an XSLT stylesheet writes input text without escaping it"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.value("disable-output-escaping") == Some("yes")
            && matches!(element.local(), "value-of" | "text")
        {
            at_attr(
                cx,
                &doc,
                element,
                "disable-output-escaping",
                "input text is written as markup without escaping",
            );
        }
    }
}
