//! A `script` of JSON, such as structured data in `application/ld+json` or an import map,
//! that is not valid JSON. Search engines and the browser ignore all of it.

use tx0_diagnostics::Span;
use tx0_json::ErrorKind;
use tx0_rule::Context;

use crate::doc::Doc;
use crate::script::{ScriptKind, Scripts};

declare!(
    JsonScriptSyntaxError,
    "json-script-syntax-error",
    Default,
    ["bug"],
    "a JSON script block is not valid JSON"
);

fn check(cx: &mut Context<'_>) {
    let scripts = Scripts::of(cx);
    let doc = Doc::of(cx);
    for script in &scripts.0 {
        if script.kind != ScriptKind::Json {
            continue;
        }
        if let Err(error) = tx0_json::parse(&script.code) {
            if matches!(error.kind, ErrorKind::DuplicateKey) {
                continue;
            }
            let at = script.offset + u32::try_from(error.offset).unwrap_or(0);
            let symbol = crate::symbol(doc.node(&doc.elements[script.element]));
            let what = match error.kind {
                ErrorKind::UnexpectedEnd => "it ends too early",
                ErrorKind::InvalidNumber => "a number is malformed",
                ErrorKind::InvalidEscape | ErrorKind::LoneSurrogate => "a string has an invalid escape",
                ErrorKind::ControlCharacter => "a string holds a control character",
                ErrorKind::TooDeep => "it nests too deeply",
                ErrorKind::TrailingCharacters => "text follows the value",
                _ => "a character is out of place",
            };
            cx.report_span(Span::new(at, at), symbol, format!("the JSON does not parse: {what}")).emit();
        }
    }
}
