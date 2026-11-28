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
/// may need some of them, so the rule is strict.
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

/// The deprecated members with what replaces them. An empty member stands for every
/// member of the package.
const DEPRECATED: [(&[u8], &[u8], &str); 22] = [
    (b"io/ioutil", b"", "the same functions of `io` and `os`"),
    (b"strings", b"Title", "`cases.Title` of `golang.org/x/text/cases`"),
    (b"bytes", b"Title", "`cases.Title` of `golang.org/x/text/cases`"),
    (b"math/rand", b"Seed", "a generator made with `rand.New(rand.NewSource(seed))`"),
    (b"math/rand", b"Read", "`crypto/rand.Read`"),
    (b"crypto/x509", b"IsEncryptedPEMBlock", "an authenticated encryption of the key"),
    (b"crypto/x509", b"DecryptPEMBlock", "an authenticated encryption of the key"),
    (b"crypto/x509", b"EncryptPEMBlock", "an authenticated encryption of the key"),
    (b"os", b"SEEK_SET", "`io.SeekStart`"),
    (b"os", b"SEEK_CUR", "`io.SeekCurrent`"),
    (b"os", b"SEEK_END", "`io.SeekEnd`"),
    (b"reflect", b"SliceHeader", "`unsafe.Slice` or `unsafe.SliceData`"),
    (b"reflect", b"StringHeader", "`unsafe.String` or `unsafe.StringData`"),
    (b"net/http", b"ErrWriteAfterFlush", "nothing; it is no longer returned"),
    (b"crypto/elliptic", b"Marshal", "`crypto/ecdh`"),
    (b"crypto/elliptic", b"Unmarshal", "`crypto/ecdh`"),
    (b"crypto/elliptic", b"GenerateKey", "`crypto/ecdh` or `crypto/ecdsa`"),
    (b"syscall", b"StringByteSlice", "`syscall.ByteSliceFromString`"),
    (b"syscall", b"StringBytePtr", "`syscall.BytePtrFromString`"),
    (b"go/importer", b"For", "`importer.ForCompiler`"),
    (b"net/http/httputil", b"NewClientConn", "`http.Client` or `http.Transport`"),
    (b"net/http/httputil", b"NewServerConn", "`http.Server`"),
];

impl Rule for DeprecatedStandardApi {
    fn info(&self) -> &RuleInfo {
        &self.0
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
            let Some((_, _, instead)) =
                DEPRECATED.iter().find(|(p, m, _)| *p == path && (m.is_empty() || *m == member))
            else {
                continue;
            };
            found.push((selector, *instead));
        }
        for node in cx.nodes_of(tx0_go::kind::TYPE_NAME) {
            let Some((path, member)) = scopes.imported(node) else { continue };
            if let Some((_, _, instead)) = DEPRECATED.iter().find(|(p, m, _)| *p == path && *m == member) {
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
            let shown = crate::syntax::one_line(cx, node);
            cx.report(node, format!("`{shown}` is deprecated")).note(format!("use {instead}")).emit();
        }
    }
}
