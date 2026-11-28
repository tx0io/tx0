use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::ARG_LIST;

use super::support::{calls_named, news_of};
use crate::scope::Scopes;
use crate::types::{STRING, Type, type_of};

/// `new FileReader(file)`, `new InputStreamReader(in)`, `text.getBytes()` and
/// `new String(bytes)` use the default charset of the machine they run on. Until Java 18
/// that depends on the operating system and locale, so the same file reads differently on
/// another machine; the `java.nio.charset` documentation and JEP 400 describe the change.
/// Passing the charset makes the conversion fixed.
///
/// Reported is `getBytes()` without arguments on a string, `new String(bytes)` with a byte
/// array alone, and the one-argument constructors of `FileReader`, `FileWriter`,
/// `InputStreamReader` and `OutputStreamWriter`.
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

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getBytes"]) {
            if call.arg_count() == 0 && call.receiver.is_some_and(|r| type_of(&scopes, r) == Some(STRING)) {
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
            if name == b"String" && type_of(&scopes, args[0]) != Some(Type::Array) {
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
