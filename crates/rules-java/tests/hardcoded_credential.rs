mod common;

use common::example;

#[test]
fn hardcoded_credential() {
    example(
        "hardcoded-credential",
        r#"
import java.sql.Connection;
import java.sql.DriverManager;

class Db {
  private static final String PASSWORD_KEY = "db.password";
  private String password = "hunter2x"; // want "a credential is written into the source"
  private String passwordPrompt = "Enter password:";
  private String secret = "";

  Connection open(String url) throws Exception {
    return DriverManager.getConnection(url, "admin", "s3cr3t!"); // want "a credential is written into the source"
  }
}
"#,
    );
}
