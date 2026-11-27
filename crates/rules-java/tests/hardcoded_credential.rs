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
  private String password = "hunter2x"; // want "`password` is written in the source"
  private String dbCredentials = "jdbc:admin";
  private String adminPassword = "changeme123";
  private String passwordPrompt = "Enter password:";
  private String secret = "";

  Connection open(String url) throws Exception {
    return DriverManager.getConnection(url, "admin", "s3cr3t!"); // want "the password of `getConnection` is written"
  }
}
"#,
    );
}

#[test]
fn hardcoded_credential_settings() {
    example(
        "hardcoded-credential",
        r#"
import java.net.PasswordAuthentication;
import java.sql.DriverManager;

class Settings {
  private static final String DB_PASSWORD = "s3cr3t!"; // want "`DB_PASSWORD` is written in the source"
  private static final String PASSWORD_KEY = "db.password";
  private static final String PASSWORD_PROPERTY = "password";
  private String password = "";
  private String apiSecret = "${API_SECRET}";
  private String passwordHint = "Use eight characters";

  void connect(String url, String user, String given) throws Exception {
    DriverManager.getConnection(url, user, "tiger123"); // want "the password of `getConnection` is written"
    DriverManager.getConnection(url, user, given);
    password = "hunter22"; // want "`password` is written in the source"
    Object auth = new PasswordAuthentication(user, "letmein1".toCharArray()); // want "the password of `PasswordAuthentication`"
  }
}
"#,
    );
}
