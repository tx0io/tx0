mod common;

use common::example;

#[test]
fn small_rsa_key() {
    example(
        "small-rsa-key",
        r#"package p

import (
	"crypto/rand"
	"crypto/rsa"
)

func keys() {
	weak, _ := rsa.GenerateKey(rand.Reader, 1024) // want "an RSA key of 1024 bits is too small"
	strong, _ := rsa.GenerateKey(rand.Reader, 4096)
	_, _ = weak, strong
}
"#,
    );
}
