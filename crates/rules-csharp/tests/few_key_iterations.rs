mod common;

use common::example;

#[test]
fn few_key_iterations() {
    example(
        "few-key-iterations",
        r#"
using System.Security.Cryptography;

class Keys
{
    byte[] Derive(string password, byte[] salt)
    {
        var a = new Rfc2898DeriveBytes(password, salt, 1000); // want "1000 iterations are too few to slow down guessing"
        var b = new Rfc2898DeriveBytes(password, salt); // want "without a count, 1000 iterations are used, too few to slow down guessing"
        var c = new Rfc2898DeriveBytes(password, salt, 600000, HashAlgorithmName.SHA256);
        return c.GetBytes(32);
    }
}
"#,
    );
}
