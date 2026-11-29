//! The security rules that need only syntax, names and the types one file shows.

mod common;

use common::example;

#[test]
fn trust_all_packages() {
    example(
        "trust-all-packages",
        r#"
import org.apache.activemq.ActiveMQConnectionFactory;

class Broker {
  void connect(ActiveMQConnectionFactory factory) {
    factory.setTrustAllPackages(true); // want "every class may now be deserialized"
    factory.setTrustAllPackages(false);
  }
}
"#,
    );
}

#[test]
fn xml_rpc_extensions() {
    example(
        "rpc-object-extensions",
        r#"
class Rpc {
  void setup(org.apache.xmlrpc.client.XmlRpcClientConfigImpl config) {
    config.setEnabledForExtensions(true); // want "serialized Java objects"
    config.setEnabledForExtensions(false);
  }
}
"#,
    );
}

#[test]
fn webview_file_access() {
    example(
        "webview-file-access",
        r#"
import android.webkit.WebSettings;
import android.webkit.WebView;

class Browser {
  void setup(WebSettings settings) {
    settings.setAllowFileAccess(true); // want "exposes local data"
    settings.setAllowUniversalAccessFromFileURLs(true); // want "exposes local data"
    WebView.setWebContentsDebuggingEnabled(true); // want "exposes local data or the debugger"
    settings.setAllowFileAccess(false);
  }
}
"#,
    );
}

#[test]
fn webview_javascript_enabled() {
    example(
        "webview-javascript-enabled",
        r#"
import android.webkit.WebSettings;

class Browser {
  void setup(WebSettings settings) {
    settings.setJavaScriptEnabled(true); // want "runs the scripts of every page"
    settings.setJavaScriptEnabled(false);
  }
}
"#,
    );
}

#[test]
fn javascript_interface() {
    example(
        "javascript-interface",
        r#"
import android.webkit.WebView;

class Bridge {
  void setup(WebView view, Object api) {
    view.addJavascriptInterface(api, "app"); // want "can call the methods of this object"
    view.loadUrl("https://example.com");
  }
}
"#,
    );
}

#[test]
fn security_debug_enabled() {
    example(
        "security-debug-enabled",
        r#"
import org.springframework.security.config.annotation.web.configuration.EnableWebSecurity;

@EnableWebSecurity(debug = true) // want "logs every request"
class DebugConfig {}

@EnableWebSecurity
class Config {}
"#,
    );
}

#[test]
fn empty_database_password() {
    example(
        "empty-database-password",
        r#"
import java.sql.Connection;
import java.sql.DriverManager;

class Db {
  Connection open(String url, String secret) throws Exception {
    Connection a = DriverManager.getConnection(url, "admin", ""); // want "empty password"
    return DriverManager.getConnection(url, "admin", secret);
  }
}
"#,
    );
}

#[test]
fn weak_password_encoder() {
    example(
        "weak-password-encoder",
        r#"
import org.springframework.security.crypto.password.NoOpPasswordEncoder;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.security.crypto.password.StandardPasswordEncoder;

class Encoders {
  PasswordEncoder plain() {
    return NoOpPasswordEncoder.getInstance(); // want "stores passwords in plain text"
  }

  PasswordEncoder fast() {
    return new StandardPasswordEncoder(); // want "fast digest"
  }

  PasswordEncoder strong() {
    return new org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder();
  }
}
"#,
    );
}

#[test]
fn command_path_lookup() {
    example(
        "command-path-lookup",
        r#"
class Tools {
  void run() throws Exception {
    Runtime.getRuntime().exec("convert in.png out.jpg"); // want "found through `PATH`"
    new ProcessBuilder("git", "status").start(); // want "found through `PATH`"
    Runtime.getRuntime().exec("/usr/bin/convert in.png out.jpg");
  }
}
"#,
    );
}

#[test]
fn insecure_xml_signature() {
    example(
        "insecure-xml-signature",
        r#"
import javax.xml.crypto.dsig.dom.DOMValidateContext;

class Signatures {
  void check(DOMValidateContext context) {
    context.setProperty("org.jcp.xml.dsig.secureValidation", Boolean.FALSE); // want "without the secure mode"
    context.setProperty("org.jcp.xml.dsig.secureValidation", Boolean.TRUE);
  }
}
"#,
    );
}

#[test]
fn external_storage() {
    example(
        "external-storage",
        r#"
import android.content.Context;
import android.os.Environment;
import java.io.File;

class Store {
  File where(Context context) {
    File a = Environment.getExternalStorageDirectory(); // want "can be read and changed by other apps"
    File b = context.getExternalFilesDir(null); // want "other apps"
    return context.getFilesDir();
  }
}
"#,
    );
}

#[test]
fn public_temp_path() {
    example(
        "public-temp-path",
        r#"
import java.io.File;
import java.nio.file.Path;
import java.nio.file.Paths;

class Temp {
  void write() {
    File a = new File("/tmp/report.txt"); // want "every user can write to"
    Path b = Paths.get("/var/tmp/cache.bin"); // want "every user can write to"
    File c = new File("/home/app/report.txt");
  }
}
"#,
    );
}

#[test]
fn unsigned_jwt() {
    example(
        "unsigned-jwt",
        r#"
import com.auth0.jwt.algorithms.Algorithm;
import io.jsonwebtoken.SignatureAlgorithm;

class Tokens {
  Object sign() {
    Algorithm a = Algorithm.none(); // want "carry no signature"
    SignatureAlgorithm b = SignatureAlgorithm.NONE; // want "carry no signature"
    return SignatureAlgorithm.HS256;
  }
}
"#,
    );
}

#[test]
fn any_http_method_mapping() {
    example(
        "any-http-method-mapping",
        r#"
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestMethod;

@RequestMapping("/bank")
class Bank {
  @RequestMapping("/transfer") // want "answers every HTTP method"
  void transfer() {}

  @RequestMapping(value = "/balance", method = RequestMethod.GET)
  void balance() {}
}
"#,
    );
}

#[test]
fn constant_salt() {
    example(
        "constant-salt",
        r#"
import javax.crypto.spec.PBEKeySpec;
import javax.crypto.spec.PBEParameterSpec;

class Keys {
  void derive(char[] password, byte[] random) {
    PBEKeySpec a = new PBEKeySpec(password, "salt".getBytes(), 1000, 256); // want "written in the code"
    byte[] fixed = {1, 2, 3, 4};
    PBEParameterSpec b = new PBEParameterSpec(fixed, 1000); // want "written in the code"
    PBEKeySpec c = new PBEKeySpec(password, random, 1000, 256);
  }
}
"#,
    );
}

#[test]
fn session_fixation_off() {
    example(
        "session-fixation-off",
        r#"
class Security {
  void configure(org.springframework.security.config.annotation.web.builders.HttpSecurity http) throws Exception {
    http.sessionManagement().sessionFixation().none(); // want "stays valid after it"
    http.sessionManagement().sessionFixation().migrateSession();
  }
}
"#,
    );
}

#[test]
fn requested_session_id() {
    example(
        "requested-session-id",
        r#"
import javax.servlet.http.HttpServletRequest;

class Sessions {
  String id(HttpServletRequest request) {
    String own = request.getSession().getId();
    return request.getRequestedSessionId(); // want "the session id the client claims"
  }
}
"#,
    );
}

#[test]
fn basic_auth_header() {
    example(
        "basic-auth-header",
        r#"
import java.net.HttpURLConnection;

class Client {
  void login(HttpURLConnection connection, String token) {
    connection.setRequestProperty("Authorization", "Basic " + token); // want "only encodes the credentials"
    connection.setRequestProperty("Authorization", "Bearer " + token);
  }
}
"#,
    );
}
