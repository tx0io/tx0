use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BLOCK, CATCH_CLAUSE};

use crate::decl;
use crate::syntax::same_tokens;

/// `catch (FileNotFoundException e) { log(e); } catch (IOException e) { log(e); }` handles
/// the subclass exactly as the superclass would. The first clause only adds a place where
/// the two handlers can drift apart.
///
/// Reported is a `catch` clause followed by one with the same body that catches
/// `Exception` or `Throwable`, or catches `IOException` where the first catches one of its
/// well-known subclasses, or `RuntimeException` where the first catches a well-known
/// unchecked exception.
pub(crate) struct RedundantSubclassCatch(RuleInfo);

impl RedundantSubclassCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "subclass-handler-duplicates-parent",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `catch` of an exception does the same as the `catch` of its superclass right after it, so it can be dropped",
        ))
    }
}

impl Default for RedundantSubclassCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantSubclassCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let io = [
            "FileNotFoundException",
            "EOFException",
            "UnsupportedEncodingException",
            "MalformedURLException",
            "UnknownHostException",
            "SocketException",
            "NoSuchFileException",
            "InterruptedIOException",
        ];
        let runtime = [
            "IllegalArgumentException",
            "IllegalStateException",
            "NullPointerException",
            "NumberFormatException",
            "UnsupportedOperationException",
            "IndexOutOfBoundsException",
            "ArithmeticException",
            "ClassCastException",
        ];
        let mut found = Vec::new();
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(next) = clause.next_sibling().filter(|n| n.kind() == CATCH_CLAUSE) else { continue };
            let (Some(body), Some(next_body)) = (clause.child(BLOCK), next.child(BLOCK)) else { continue };
            if !same_tokens(body, next_body) {
                continue;
            }
            let first: Vec<_> =
                decl::caught_types(clause).into_iter().filter_map(decl::simple_name).collect();
            let second: Vec<_> = decl::caught_types(next).into_iter().filter_map(decl::simple_name).collect();
            let [parent] = second.as_slice() else { continue };
            let covered = first.iter().all(|child| match *parent {
                b"Exception" => *child != b"Throwable" && *child != b"Error",
                b"Throwable" => true,
                b"IOException" => io.iter().any(|x| x.as_bytes() == *child),
                b"RuntimeException" => runtime.iter().any(|x| x.as_bytes() == *child),
                _ => false,
            });
            if covered && !first.is_empty() {
                found.push(clause);
            }
        }
        for clause in found {
            let Some(keyword) = clause.first_token() else { continue };
            super::facts::report_token(cx, keyword, "the next handler does the same for this exception");
        }
    }
}
