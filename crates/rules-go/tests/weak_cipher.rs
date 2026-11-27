mod common;

use common::example;

#[test]
fn weak_cipher() {
    example(
        "weak-cipher",
        r#"package p

import (
	"crypto/aes"
	"crypto/cipher"
	"crypto/des"
	"crypto/rc4"
)

func f(key []byte) (cipher.Block, error) {
	if _, err := rc4.NewCipher(key); err != nil { // want "RC4 is too weak to protect data"
		return nil, err
	}
	if len(key) == 24 {
		return des.NewTripleDESCipher(key) // want "triple DES is too weak to protect data"
	}
	return aes.NewCipher(key)
}
"#,
    );
}
