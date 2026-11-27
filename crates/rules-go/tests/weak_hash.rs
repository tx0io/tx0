mod common;

use common::example;

#[test]
fn weak_hash() {
    example(
        "weak-hash",
        r#"package p

import (
	"crypto/md5"
	"crypto/sha1"
	"crypto/sha256"
)

func f(data []byte) []byte {
	a := md5.Sum(data) // want "MD5 is broken for collisions"
	h := sha1.New() // want "SHA-1 is broken for collisions"
	h.Write(data)
	b := sha256.Sum256(data)
	return append(append(a[:], h.Sum(nil)...), b[:]...)
}
"#,
    );
}
