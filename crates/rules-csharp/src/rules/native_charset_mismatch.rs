use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ATTRIBUTE, ATTRIBUTE_ARG, ATTRIBUTE_ARGS, ATTRIBUTE_LIST, IDENT, METHOD_DECL, MODIFIERS, NAME,
    NAMED_TYPE, PARAM, PARAM_LIST,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{attributes, name_text, string_value, text_has};
use crate::types::{type_child, type_text};

/// Windows exports most functions that take text twice: `CreateFileW` takes UTF-16 and
/// `CreateFileA` takes the ANSI code page. `[DllImport]` marshals `string` and
/// `StringBuilder` as ANSI unless `CharSet` says otherwise, so a declaration of a `...W`
/// function without `CharSet = CharSet.Unicode` passes one byte per character where the
/// function reads two: names come out garbled or cut short, and buffers overrun. The
/// opposite holds for a `...A` function declared with `CharSet.Unicode`.
///
/// Reported are `[DllImport]` declarations whose entry point, or method name without one,
/// ends in `W` or `A` after a lower-case letter, with a `string`, `StringBuilder` or
/// `char[]` parameter without its own `[MarshalAs]`, whose `CharSet` does not match the
/// suffix. `CharSet.Auto` is Unicode on every current platform and counts as such.
pub(crate) struct NativeCharsetMismatch(RuleInfo);

impl NativeCharsetMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "native-charset-mismatch",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a native function for wide or narrow text is declared with the other character set, so its strings are garbled",
        ))
    }
}

impl Default for NativeCharsetMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NativeCharsetMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["DllImport"]) {
            return;
        }
        for decl in cx.nodes_of(METHOD_DECL) {
            let Some(import) = dll_import(decl) else { continue };
            let args: Vec<SyntaxNode<'_>> = import
                .child(ATTRIBUTE_ARGS)
                .into_iter()
                .flat_map(SyntaxNode::children)
                .filter(|a| a.kind() == ATTRIBUTE_ARG)
                .collect();
            let named = |key: &[u8]| {
                args.iter()
                    .find(|a| a.child_tokens().any(|t| t.kind() == IDENT && t.text() == key))
                    .and_then(|a| a.first_child())
            };
            let entry = named(b"EntryPoint").and_then(string_value).unwrap_or_else(|| name_text(decl));
            let wide = match entry.as_bytes() {
                [.., before, b'W'] if before.is_ascii_lowercase() => true,
                [.., before, b'A'] if before.is_ascii_lowercase() => false,
                _ => continue,
            };
            let charset = named(b"CharSet").map(|c| c.text().to_vec());
            let unicode = charset.as_deref().is_some_and(|c| c.ends_with(b"Unicode") || c.ends_with(b"Auto"));
            if unicode == wide || !has_text_parameter(decl) {
                continue;
            }
            let (expected, got) = if wide {
                ("CharSet = CharSet.Unicode", if charset.is_some() { "ANSI" } else { "the default ANSI" })
            } else {
                ("CharSet = CharSet.Ansi", "Unicode")
            };
            let kind = if wide { "UTF-16" } else { "ANSI" };
            cx.report(
                decl.child(NAME).unwrap_or(decl),
                format!("`{entry}` takes {kind} text but its strings are marshalled as {got}"),
            )
            .note(format!("declare it with `{expected}`"))
            .emit();
        }
    }
}

/// The `[DllImport]` attribute of a method, if it has one.
fn dll_import(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    decl.child(MODIFIERS)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|l| l.kind() == ATTRIBUTE_LIST)
        .flat_map(SyntaxNode::children)
        .filter(|a| a.kind() == ATTRIBUTE)
        .find(|a| {
            a.child(NAMED_TYPE)
                .and_then(|t| t.child_tokens().filter(|t| t.kind() == IDENT).last())
                .is_some_and(|t| t.text() == b"DllImport" || t.text() == b"DllImportAttribute")
        })
}

/// Whether a method has a text parameter that the declaration's character set marshals.
fn has_text_parameter(decl: SyntaxNode<'_>) -> bool {
    decl.child(PARAM_LIST).into_iter().flat_map(SyntaxNode::children).filter(|p| p.kind() == PARAM).any(|p| {
        let ty = type_child(p).map(type_text).unwrap_or_default();
        let text = matches!(ty.rsplit('.').next(), Some("string" | "String" | "StringBuilder" | "char[]"));
        text && !attributes(p).iter().any(|a| a == "MarshalAs")
    })
}
