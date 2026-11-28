mod common;

use common::example;

#[test]
fn weak_cipher() {
    example(
        "weak-cipher",
        r#"
using System.Security.Cryptography;

class Ciphers
{
    void Make()
    {
        var des = DES.Create(); // want "`DES` is a weak or obsolete cipher"
        var rc2 = new RC2CryptoServiceProvider(); // want "`RC2CryptoServiceProvider` is a weak or obsolete cipher"
        using var aes = Aes.Create();
    }
}
"#,
    );
}
