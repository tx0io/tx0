mod common;

use common::example;

#[test]
fn old_tls_version() {
    example(
        "old-tls-version",
        r#"package p

import "crypto/tls"

func configs() []*tls.Config {
	a := &tls.Config{MinVersion: tls.VersionTLS10} // want "TLS 1.0 is deprecated and weak"
	b := &tls.Config{}
	b.MinVersion = tls.VersionSSL30 // want "SSL 3.0 is deprecated and weak"
	c := &tls.Config{MinVersion: tls.VersionTLS12, MaxVersion: tls.VersionTLS13}
	return []*tls.Config{a, b, c}
}
"#,
    );
}
