use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, SELECTOR_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, method_call, unparen};

/// `ioutil.ReadFile(path)` or `strings.Title(name)`: the standard library marks some of
/// its functions as deprecated when a better replacement exists, because they are unsafe,
/// wrong for some inputs, or merely moved. They keep working, but their documentation
/// names what to use instead, and some, such as `x509.DecryptPEMBlock`, are insecure.
///
/// Reported are uses of deprecated members of the standard library, resolved through the
/// imports: the functions of `io/ioutil`, `strings.Title`, `bytes.Title`, `rand.Seed` and
/// `rand.Read` of `math/rand`, `x509.IsEncryptedPEMBlock`, `x509.DecryptPEMBlock`,
/// `x509.EncryptPEMBlock`, `os.SEEK_SET`, `os.SEEK_CUR`, `os.SEEK_END`,
/// `reflect.SliceHeader`, `reflect.StringHeader`, `http.ErrWriteAfterFlush`,
/// `elliptic.Marshal`, `elliptic.Unmarshal`, `elliptic.GenerateKey`, a few of `syscall`,
/// `go/importer` and `net/http/httputil`, and calls of a method `InterfaceData` without
/// arguments in a file that imports `reflect`. Code that still supports old Go versions
/// may need some of them, so the rule is strict, and a member deprecated after Go 1.11 is
/// reported only where the `go.mod` names the version that deprecated it or a later one,
/// since its replacement may not exist before.
pub(crate) struct DeprecatedStandardApi(RuleInfo);

impl DeprecatedStandardApi {
    pub(crate) fn new() -> Self {
        Self(info(
            "deprecated-standard-api",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a member of the standard library that its documentation marks as deprecated is used",
        ))
    }
}

impl Default for DeprecatedStandardApi {
    fn default() -> Self {
        Self::new()
    }
}

/// The deprecated members with what replaces them and the minor version of Go 1 that
/// deprecated them. An empty member stands for every member of the package.
const DEPRECATED: [(&[u8], &[u8], &str, u32); 22] = [
    (b"io/ioutil", b"", "the same functions of `io` and `os`", 16),
    (b"strings", b"Title", "`cases.Title` of `golang.org/x/text/cases`", 18),
    (b"bytes", b"Title", "`cases.Title` of `golang.org/x/text/cases`", 18),
    (b"math/rand", b"Seed", "a generator made with `rand.New(rand.NewSource(seed))`", 20),
    (b"math/rand", b"Read", "`crypto/rand.Read`", 20),
    (b"crypto/x509", b"IsEncryptedPEMBlock", "an authenticated encryption of the key", 16),
    (b"crypto/x509", b"DecryptPEMBlock", "an authenticated encryption of the key", 16),
    (b"crypto/x509", b"EncryptPEMBlock", "an authenticated encryption of the key", 16),
    (b"os", b"SEEK_SET", "`io.SeekStart`", 7),
    (b"os", b"SEEK_CUR", "`io.SeekCurrent`", 7),
    (b"os", b"SEEK_END", "`io.SeekEnd`", 7),
    (b"reflect", b"SliceHeader", "`unsafe.Slice` or `unsafe.SliceData`", 21),
    (b"reflect", b"StringHeader", "`unsafe.String` or `unsafe.StringData`", 21),
    (b"net/http", b"ErrWriteAfterFlush", "nothing; it is no longer returned", 7),
    (b"crypto/elliptic", b"Marshal", "`crypto/ecdh`", 21),
    (b"crypto/elliptic", b"Unmarshal", "`crypto/ecdh`", 21),
    (b"crypto/elliptic", b"GenerateKey", "`crypto/ecdh` or `crypto/ecdsa`", 21),
    (b"syscall", b"StringByteSlice", "`syscall.ByteSliceFromString`", 7),
    (b"syscall", b"StringBytePtr", "`syscall.BytePtrFromString`", 7),
    (b"go/importer", b"For", "`importer.ForCompiler`", 12),
    (b"net/http/httputil", b"NewClientConn", "`http.Client` or `http.Transport`", 7),
    (b"net/http/httputil", b"NewServerConn", "`http.Server`", 7),
];

impl Rule for DeprecatedStandardApi {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
        Some(crate::version::GO_MOD)
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let packages: Vec<&[u8]> =
            DEPRECATED.iter().map(|(p, ..)| *p).filter(|p| scope::imports(tree, p)).collect();
        if packages.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for selector in cx.nodes_of(SELECTOR_EXPR) {
            let Some((path, member)) = scopes.imported(unparen(selector)) else { continue };
            let Some((_, _, instead, _)) = DEPRECATED.iter().find(|(p, m, _, since)| {
                *p == path && (m.is_empty() || *m == member) && deprecated(cx, *since)
            }) else {
                continue;
            };
            found.push((selector, *instead));
        }
        for node in cx.nodes_of(tx0_go::kind::TYPE_NAME) {
            let Some((path, member)) = scopes.imported(node) else { continue };
            if let Some((_, _, instead, _)) = DEPRECATED
                .iter()
                .find(|(p, m, _, since)| *p == path && *m == member && deprecated(cx, *since))
            {
                found.push((node, *instead));
            }
        }
        if packages.contains(&&b"reflect"[..]) {
            for call in cx.nodes_of(CALL_EXPR) {
                if matches!(method_call(call), Some((_, b"InterfaceData"))) && arguments(call).is_empty() {
                    found.push((call, "nothing; the method cannot be used safely"));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, instead) in found {
            let shown = cx.one_line(node);
            cx.report(node, format!("`{shown}` is deprecated")).note(format!("use {instead}")).emit();
        }
    }
}

/// Whether a member deprecated in the given minor version of Go 1 is deprecated for the
/// checked file: always for versions up to 1.11, which every module has, and for later
/// ones when the `go.mod` names that version or a later one, since the replacement may not
/// exist before.
fn deprecated(cx: &Context<'_>, since: u32) -> bool {
    since <= 11 || crate::version::at_least(cx, since)
}
