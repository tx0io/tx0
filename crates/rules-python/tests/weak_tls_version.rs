mod common;

use common::example;

#[test]
fn weak_tls_version() {
    example(
        "weak-tls-version",
        r#"
import ssl
from ssl import TLSVersion


def contexts():
    a = ssl.SSLContext(ssl.PROTOCOL_TLSv1)  # want "`ssl.PROTOCOL_TLSv1` selects a protocol version with known attacks"
    a.minimum_version = TLSVersion.TLSv1_1  # want "`ssl.TLSVersion.TLSv1_1` selects"
    b = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    b.minimum_version = ssl.TLSVersion.TLSv1_2
    return a, b
"#,
    );
}
