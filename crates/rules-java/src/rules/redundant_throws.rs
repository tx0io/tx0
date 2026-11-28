use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::THROWS_CLAUSE;

use crate::decl;

/// `throws IOException, FileNotFoundException` lists a subclass of an exception already
/// listed, and `throws Exception, IOException` one that `Exception` covers; the extra
/// entries say nothing to callers, who must handle the broad type anyway.
///
/// Reported is an exception in a `throws` clause that appears twice, or that is a known
/// subclass of another listed one among the common JDK exceptions.
pub(crate) struct RedundantThrows(RuleInfo);

impl RedundantThrows {
    pub(crate) fn new() -> Self {
        Self(info(
            "overlapping-throws",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a throws clause lists an exception twice, or one that another listed exception covers",
        ))
    }
}

impl Default for RedundantThrows {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantThrows {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[THROWS_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for clause in cx.nodes_of(THROWS_CLAUSE) {
            let types: Vec<_> =
                clause.children().filter_map(|t| decl::simple_name(t).map(|n| (t, n))).collect();
            for (i, (node, name)) in types.iter().enumerate() {
                let covered = types.iter().enumerate().any(|(j, (_, other))| {
                    (j < i && other == name) || (j != i && other != name && covers(other, name))
                });
                if covered {
                    found.push((
                        *node,
                        format!(
                            "`{}` is already covered by another exception of this clause",
                            String::from_utf8_lossy(name)
                        ),
                    ));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// Whether the exception `parent` covers `child` among common JDK exceptions.
fn covers(parent: &[u8], child: &[u8]) -> bool {
    let chain: &[&[u8]] = match child {
        b"FileNotFoundException"
        | b"EOFException"
        | b"UnsupportedEncodingException"
        | b"MalformedURLException"
        | b"UnknownHostException"
        | b"SocketException"
        | b"InterruptedIOException" => &[b"IOException", b"Exception", b"Throwable"],
        b"IOException"
        | b"InterruptedException"
        | b"ReflectiveOperationException"
        | b"SQLException"
        | b"TimeoutException"
        | b"ExecutionException"
        | b"GeneralSecurityException"
        | b"URISyntaxException"
        | b"CloneNotSupportedException"
        | b"RuntimeException" => &[b"Exception", b"Throwable"],
        b"ClassNotFoundException"
        | b"NoSuchMethodException"
        | b"NoSuchFieldException"
        | b"IllegalAccessException"
        | b"InstantiationException"
        | b"InvocationTargetException" => &[b"ReflectiveOperationException", b"Exception", b"Throwable"],
        b"Exception" | b"Error" => &[b"Throwable"],
        _ => &[],
    };
    chain.contains(&parent)
}
