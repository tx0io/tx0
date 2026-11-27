//! The rules on security patterns: cryptography, transport, parsers, injection and
//! secrets.

mod common;

use common::example;

#[test]
fn csrf_disabled() {
    example(
        "forgery-protection-off",
        r#"
class Security {
  void configure(Http http) throws Exception {
    http.csrf().disable(); // want "the protection against cross-site request forgery is turned off"
    http.csrf(csrf -> csrf.disable()); // want "is turned off"
    http.csrf(Configurer::disable); // want "is turned off"
    http.csrf(csrf -> csrf.ignoringRequestMatchers("/webhook"));
    http.cors().disable();
  }
}
"#,
    );
}

#[test]
fn ldap_unsafe_options() {
    example(
        "ldap-unsafe-options",
        r#"
import java.util.Hashtable;
import javax.naming.Context;
import javax.naming.directory.SearchControls;

class Directory {
  void search(Hashtable<String, String> env, SearchControls given) {
    Object objects = new SearchControls(SearchControls.SUBTREE_SCOPE, 0, 0, null, true, true); // want "this search turns directory entries into Java objects"
    Object plain = new SearchControls(SearchControls.SUBTREE_SCOPE, 0, 0, null, false, true);
    given.setReturningObjFlag(true); // want "turns directory entries into Java objects"
    env.put(Context.SECURITY_AUTHENTICATION, "none"); // want "this LDAP connection binds without credentials"
    env.put(Context.SECURITY_AUTHENTICATION, "simple");
  }
}
"#,
    );
}

#[test]
fn shared_temp_file() {
    example(
        "shared-temp-file",
        r#"
import java.io.File;
import java.nio.file.Files;

class Scratch {
  void make() throws Exception {
    File a = File.createTempFile("cache", ".tmp"); // want "`File.createTempFile` leaves the file with the default permissions"
    Object b = Files.createTempFile("cache", ".tmp");
  }
}
"#,
    );
}

#[test]
fn cleartext_url() {
    example(
        "unencrypted-url",
        r#"
import java.net.URI;
import java.net.URL;

class Endpoints {
  void open() throws Exception {
    URL a = new URL("http://api.partner.net/v1/data"); // want "`http` sends data without encryption"
    URL b = new URL("https://api.partner.net/v1/data");
    URL c = new URL("http://localhost:8080/health");
    URI d = URI.create("ftp://files.partner.net/drop"); // want "`ftp` sends data"
    URI e = URI.create("http://www.example.com/");
  }
}
"#,
    );
}
