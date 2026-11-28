mod common;

use common::example;

#[test]
fn hardcoded_credential() {
    example(
        "hardcoded-credential",
        r#"
class Settings
{
    private const string DbPassword = "s3cr3t!x"; // want "`DbPassword` is set to a secret written in the code"
    public string ApiKey { get; set; } = "a8f5f167f44f4964e6c998dee827110c"; // want "`ApiKey` is set to a secret written in the code"
    private const string PasswordField = "password";

    void Connect(Options options)
    {
        options.Password = "hunter22"; // want "`Password` is set to a secret written in the code"
        options.Password = "";
        var passwordPrompt = "Enter password";
    }
}

class Options
{
    public string Password;
}
"#,
    );
}
