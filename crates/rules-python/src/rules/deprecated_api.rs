use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, DOTTED_NAME, IMPORT_FROM_STMT, IMPORT_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{callee_last, guess, qualified};
use crate::scope::Scopes;

/// Standard library and test APIs that newer versions removed, or are about to:
///
/// - modules removed in Python 3.12 and 3.13, such as `imp`, `distutils`, `asyncore`,
///   `asynchat`, `smtpd`, `cgi`, `cgitb`, `pipes`, `telnetlib`, `crypt`, `nntplib` and
///   `audioop`, whose import fails;
/// - `logging.warn` and the `warn` method of loggers, deprecated since 3.3 and removed
///   in 3.13;
/// - the `unittest` aliases such as `assertEquals` and `failUnless`, removed in 3.12;
/// - `pytest.yield_fixture`, removed in pytest 8;
/// - `inspect.getargspec`, removed in 3.11.
pub(crate) struct DeprecatedApi(RuleInfo);

impl DeprecatedApi {
    pub(crate) fn new() -> Self {
        Self(info(
            "deprecated-api",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a module or function that newer Python or pytest versions removed is used",
        ))
    }
}

impl Default for DeprecatedApi {
    fn default() -> Self {
        Self::new()
    }
}

const MODULES: &[(&str, &str)] = &[
    ("imp", "3.12"),
    ("distutils", "3.12"),
    ("asyncore", "3.12"),
    ("asynchat", "3.12"),
    ("smtpd", "3.12"),
    ("cgi", "3.13"),
    ("cgitb", "3.13"),
    ("pipes", "3.13"),
    ("telnetlib", "3.13"),
    ("crypt", "3.13"),
    ("nntplib", "3.13"),
    ("audioop", "3.13"),
    ("aifc", "3.13"),
    ("sunau", "3.13"),
    ("sndhdr", "3.13"),
    ("imghdr", "3.13"),
    ("mailcap", "3.13"),
    ("msilib", "3.13"),
    ("nis", "3.13"),
    ("ossaudiodev", "3.13"),
    ("spwd", "3.13"),
    ("uu", "3.13"),
    ("xdrlib", "3.13"),
    ("chunk", "3.13"),
];

const UNITTEST_ALIASES: &[(&str, &str)] = &[
    ("assertEquals", "assertEqual"),
    ("assertNotEquals", "assertNotEqual"),
    ("assertAlmostEquals", "assertAlmostEqual"),
    ("assertNotAlmostEquals", "assertNotAlmostEqual"),
    ("assert_", "assertTrue"),
    ("failUnless", "assertTrue"),
    ("failIf", "assertFalse"),
    ("failUnlessEqual", "assertEqual"),
    ("failIfEqual", "assertNotEqual"),
    ("failUnlessRaises", "assertRaises"),
    ("failUnlessAlmostEqual", "assertAlmostEqual"),
    ("failIfAlmostEqual", "assertNotAlmostEqual"),
    ("assertRegexpMatches", "assertRegex"),
    ("assertNotRegexpMatches", "assertNotRegex"),
    ("assertRaisesRegexp", "assertRaisesRegex"),
    ("assertDictContainsSubset", "a comparison of the items"),
];

/// The first module name of an import statement's module, and the node to report.
fn imported_modules(stmt: SyntaxNode<'_>) -> Vec<(String, SyntaxNode<'_>)> {
    let first =
        |dotted: SyntaxNode<'_>| dotted.first_token().map(|t| String::from_utf8_lossy(t.text()).into_owned());
    if stmt.kind() == IMPORT_FROM_STMT {
        // A relative import names a module of the project.
        if stmt.child_tokens().any(|t| t.kind() == tx0_python::kind::DOT) {
            return Vec::new();
        }
        return stmt.child(DOTTED_NAME).and_then(|d| Some((first(d)?, d))).into_iter().collect();
    }
    stmt.children()
        .filter_map(|alias| alias.child(DOTTED_NAME))
        .filter_map(|d| Some((first(d)?, d)))
        .collect()
}

impl Rule for DeprecatedApi {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<(SyntaxNode<'_>, String)> = Vec::new();
        for kind in [IMPORT_STMT, IMPORT_FROM_STMT] {
            for stmt in cx.nodes_of(kind) {
                // `try: import imp except ImportError:` already handles the removal.
                if stmt.ancestors().any(|a| a.kind() == tx0_python::kind::TRY_STMT) {
                    continue;
                }
                for (module, node) in imported_modules(stmt) {
                    if let Some((_, version)) = MODULES.iter().find(|(m, _)| *m == module) {
                        found.push((node, format!("the module `{module}` was removed in Python {version}")));
                    }
                }
            }
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(last) = callee_last(call) else { continue };
            let Some(callee) = call.first_child().filter(|c| c.kind() == ATTRIBUTE_EXPR) else { continue };
            if let Some((old, new)) = UNITTEST_ALIASES.iter().find(|(old, _)| old.as_bytes() == last) {
                if callee.first_child().is_some_and(|r| r.text() == b"self") {
                    found.push((callee, format!("`{old}` was removed in Python 3.12; use `{new}`")));
                }
                continue;
            }
            let wanted = match last {
                b"warn" => "logging.warn",
                b"yield_fixture" => "pytest.yield_fixture",
                b"getargspec" => "inspect.getargspec",
                _ => continue,
            };
            if guess(cx, callee).is_none_or(|g| g != wanted) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if qualified(scopes, callee).as_deref() == Some(wanted) {
                let message = match wanted {
                    "logging.warn" => "`logging.warn` was removed in Python 3.13; use `logging.warning`",
                    "pytest.yield_fixture" => {
                        "`pytest.yield_fixture` was removed in pytest 8; use `pytest.fixture`"
                    }
                    _ => "`inspect.getargspec` was removed in Python 3.11; use `inspect.signature`",
                };
                found.push((callee, message.to_owned()));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
