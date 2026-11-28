mod common;

use common::example;

#[test]
fn short_rsa_key() {
    example(
        "short-rsa-key",
        r#"
using System.Security.Cryptography;

class Keys
{
    void Make()
    {
        var a = new RSACryptoServiceProvider(1024); // want "a key of 1024 bits is too short; use at least 2048"
        var b = RSA.Create(512); // want "a key of 512 bits is too short; use at least 2048"
        var c = RSA.Create(4096);
        var rsa = RSA.Create();
        rsa.KeySize = 1024; // want "a key of 1024 bits is too short; use at least 2048"
    }
}
"#,
    );
}
