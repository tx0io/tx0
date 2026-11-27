use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{CATCH_CLAUSE, NAMED_TYPE, TRY_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// `catch (Exception $e) { ... } catch (RuntimeException $e) { ... }`: catch clauses are
/// tried in order, so a clause for a class after a clause for one of its parents is never
/// reached. Only PHP's own exception classes are known here, so classes declared in the
/// project are not compared.
pub(crate) struct UnreachableCatch(RuleInfo);

impl UnreachableCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "unreachable-catch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a catch clause follows one for a parent class and is never reached",
        ))
    }
}

/// The parent of each of PHP's built-in throwables.
const PARENTS: [(&str, &str); 26] = [
    ("exception", "throwable"),
    ("error", "throwable"),
    ("errorexception", "exception"),
    ("runtimeexception", "exception"),
    ("logicexception", "exception"),
    ("jsonexception", "exception"),
    ("pdoexception", "runtimeexception"),
    ("outofboundsexception", "runtimeexception"),
    ("overflowexception", "runtimeexception"),
    ("rangeexception", "runtimeexception"),
    ("underflowexception", "runtimeexception"),
    ("unexpectedvalueexception", "runtimeexception"),
    ("badfunctioncallexception", "logicexception"),
    ("badmethodcallexception", "badfunctioncallexception"),
    ("domainexception", "logicexception"),
    ("invalidargumentexception", "logicexception"),
    ("lengthexception", "logicexception"),
    ("outofrangeexception", "logicexception"),
    ("typeerror", "error"),
    ("argumentcounterror", "typeerror"),
    ("valueerror", "error"),
    ("arithmeticerror", "error"),
    ("divisionbyzeroerror", "arithmeticerror"),
    ("compileerror", "error"),
    ("parseerror", "compileerror"),
    ("unhandledmatcherror", "error"),
];

/// Whether `class` is `ancestor` or derives from it, among the built-in classes.
fn derives(class: &str, ancestor: &str) -> bool {
    let mut current = class;
    loop {
        if current == ancestor {
            return true;
        }
        match PARENTS.iter().find(|(c, _)| *c == current) {
            Some((_, parent)) => current = parent,
            None => return false,
        }
    }
}

impl Rule for UnreachableCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Only names that are certainly the global classes: written with a leading
        // backslash, or in a file without a namespace and without imports of that name.
        let namespaced = cx.text().contains("namespace ");
        for stmt in cx.nodes_of(TRY_STMT) {
            let mut caught: Vec<(String, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
            for clause in stmt.children().filter(|c| c.kind() == CATCH_CLAUSE) {
                for ty in clause.children().filter(|c| c.kind() == NAMED_TYPE) {
                    let text = String::from_utf8_lossy(ty.text()).into_owned();
                    let global = match text.strip_prefix('\\') {
                        Some(rest) if !rest.contains('\\') => rest.to_ascii_lowercase(),
                        None if !namespaced && !text.contains('\\') => text.to_ascii_lowercase(),
                        _ => continue,
                    };
                    if !derives(&global, "throwable") {
                        continue;
                    }
                    if let Some((parent, earlier)) = caught.iter().find(|(p, _)| derives(&global, p)) {
                        let short = text.trim_start_matches('\\').to_owned();
                        let parent = parent.clone();
                        cx.report(ty, format!("`{short}` is already caught by an earlier clause"))
                            .label(*earlier, format!("`{parent}` is caught here"))
                            .note("an earlier clause for a parent class takes every such exception")
                            .emit();
                        continue;
                    }
                    caught.push((global, ty));
                }
            }
        }
    }
}
