mod common;

use common::example;

#[test]
fn ecb_mode() {
    example(
        "ecb-mode",
        r#"
using System.Security.Cryptography;

class Encrypt
{
    void Setup(Aes aes)
    {
        aes.Mode = CipherMode.ECB; // want "ECB mode shows patterns of the plaintext"
        aes.Mode = CipherMode.CBC;
    }
}
"#,
    );
}
