use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};

use super::info;
use tx0_java::kind::{ARG_LIST, ARRAY_TYPE, BYTE_KW, LITERAL, METHOD_CALL, NEW_ARRAY_EXPR, PRIMITIVE_TYPE};
use tx0_syntax::SyntaxNode;

use super::support::{calls_named, news_of};
use crate::scope::Scopes;
use crate::types::{STRING, Type, type_of};

/// `new FileReader(file)`, `new InputStreamReader(in)`, `text.getBytes()` and
/// `new String(bytes)` use the default charset of the machine they run on. Until Java 18
/// that depends on the operating system and locale, so the same file reads differently on
/// another machine; the `java.nio.charset` documentation and JEP 400 describe the change.
/// Passing the charset makes the conversion fixed.
///
/// Reported is `getBytes()` without arguments on a string other than `""`, `new String(bytes)`
/// with a byte array alone, and the one-argument constructors of `FileReader`, `FileWriter`,
/// `InputStreamReader` and `OutputStreamWriter`. `new String(chars)` with a `char` array
/// converts no bytes and is left alone.
///
/// Not reported where the build file names Java 18 or later, whose default charset is
/// UTF-8 on every machine.
pub(crate) struct DefaultCharset(RuleInfo);

impl DefaultCharset {
    pub(crate) fn new() -> Self {
        Self(info(
            "platform-charset",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "text is converted to or from bytes with the platform default charset",
        ))
    }
}

impl Default for DefaultCharset {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultCharset {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL, tx0_java::kind::NEW_EXPR])
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::at_least(cx, 18) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getBytes"]) {
            let text = |r: SyntaxNode<'_>| type_of(&scopes, r) == Some(STRING) && !empty_literal(r);
            if call.arg_count() == 0 && call.receiver.is_some_and(text) {
                found.push((node, "`getBytes()` uses the platform default charset".to_owned()));
            }
        }
        for new in
            news_of(cx, &["FileReader", "FileWriter", "InputStreamReader", "OutputStreamWriter", "String"])
        {
            let args: Vec<_> = new.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default();
            if args.len() != 1 {
                continue;
            }
            let name =
                new.child(tx0_java::kind::CLASS_TYPE).and_then(crate::decl::simple_name).unwrap_or_default();
            if name == b"String"
                && (type_of(&scopes, args[0]) != Some(Type::Array) || !bytes(&scopes, args[0]))
            {
                continue;
            }
            let name = String::from_utf8_lossy(name);
            found.push((new, format!("`new {name}` without a charset uses the platform default")));
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// Whether the expression is the literal `""`.
fn empty_literal(expr: SyntaxNode<'_>) -> bool {
    let expr = crate::syntax::unparen(expr);
    expr.kind() == LITERAL && expr.text() == b"\"\""
}

/// Whether an array may hold bytes: not when its declaration, its creation or the call
/// that returns it shows another element type, as `char[]` or `toCharArray()`.
fn bytes(scopes: &Scopes<'_>, array: SyntaxNode<'_>) -> bool {
    let array = crate::syntax::unparen(array);
    let element = if array.kind() == METHOD_CALL {
        return crate::syntax::Call::of(array).is_none_or(|c| c.name.text() != b"toCharArray");
    } else if array.kind() == NEW_ARRAY_EXPR {
        array.children().find(|c| c.kind() == PRIMITIVE_TYPE || c.kind() == ARRAY_TYPE)
    } else {
        scopes.variable_of(array).and_then(|v| v.ty)
    };
    let Some(mut ty) = element else { return true };
    while ty.kind() == ARRAY_TYPE {
        let Some(inner) = ty.first_child() else { return true };
        ty = inner;
    }
    ty.kind() != PRIMITIVE_TYPE || ty.last_token().is_some_and(|t| t.kind() == BYTE_KW)
}
