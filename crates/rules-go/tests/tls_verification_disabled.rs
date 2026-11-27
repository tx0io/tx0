mod common;

use common::example;

#[test]
fn tls_verification_disabled() {
    example(
        "tls-verification-disabled",
        r#"package p

import (
	"crypto/tls"
	"net/http"
)

func client(insecure bool) *http.Client {
	cfg := &tls.Config{InsecureSkipVerify: true} // want "certificate verification is turned off, so any server is trusted"
	other := &tls.Config{}
	other.InsecureSkipVerify = true // want "certificate verification is turned off, so any server is trusted"
	chosen := &tls.Config{InsecureSkipVerify: insecure}
	_ = chosen
	_ = other
	return &http.Client{Transport: &http.Transport{TLSClientConfig: cfg}}
}
"#,
    );
}
