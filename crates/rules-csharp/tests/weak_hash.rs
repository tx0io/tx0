mod common;

use common::example;

#[test]
fn weak_hash() {
    example(
        "weak-hash",
        r#"
using System.Security.Cryptography;

class Hashes
{
    byte[] Digest(byte[] data)
    {
        using var md5 = MD5.Create(); // want "`MD5` is a broken hash algorithm"
        var sha1 = new SHA1CryptoServiceProvider(); // want "`SHA1CryptoServiceProvider` is a broken hash algorithm"
        using var sha256 = SHA256.Create();
        return sha256.ComputeHash(data);
    }
}
"#,
    );
}
