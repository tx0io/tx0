//! The rules on security patterns: cryptography, transport, parsers, injection and
//! secrets.

mod common;

use common::example;

#[test]
fn weak_hash() {
    example(
        "weak-hash",
        r#"
import java.security.MessageDigest;
import org.apache.commons.codec.digest.DigestUtils;
import com.google.common.hash.Hashing;

class Fingerprints {
  byte[] digest(byte[] data) throws Exception {
    MessageDigest md5 = MessageDigest.getInstance("MD5"); // want "`MD5` is a hash function with known collisions"
    MessageDigest sha1 = MessageDigest.getInstance("SHA-1"); // want "`SHA-1` is a hash"
    MessageDigest good = MessageDigest.getInstance("SHA-256");
    String hex = DigestUtils.md5Hex(data); // want "`md5Hex` is a hash"
    Object guava = Hashing.sha1(); // want "`sha1` is a hash"
    Object fine = Hashing.sha256();
    return good.digest(data);
  }
}
"#,
    );
}

#[test]
fn weak_cipher() {
    example(
        "weak-cipher",
        r#"
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;

class Vault {
  void setUp() throws Exception {
    Cipher des = Cipher.getInstance("DES/CBC/PKCS5Padding"); // want "`Cipher` is asked for the weak cipher `DES/CBC/PKCS5Padding`"
    Cipher rc4 = Cipher.getInstance("RC4"); // want "weak cipher `RC4`"
    KeyGenerator keys = KeyGenerator.getInstance("DESede"); // want "`KeyGenerator` is asked for the weak cipher `DESede`"
    Cipher aes = Cipher.getInstance("AES/GCM/NoPadding");
  }
}
"#,
    );
}

#[test]
fn insecure_cipher_mode() {
    example(
        "insecure-cipher-mode",
        r#"
import javax.crypto.Cipher;

class Vault {
  void setUp() throws Exception {
    Cipher a = Cipher.getInstance("AES/ECB/PKCS5Padding"); // want "`AES/ECB/PKCS5Padding` uses ECB mode"
    Cipher b = Cipher.getInstance("AES"); // want "`AES` names no mode, and the default is ECB"
    Cipher c = Cipher.getInstance("RSA/ECB/NoPadding"); // want "`RSA/ECB/NoPadding` is RSA without padding"
    Cipher d = Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding");
    Cipher e = Cipher.getInstance("AES/GCM/NoPadding");
    Cipher f = Cipher.getInstance("ChaCha20-Poly1305");
  }
}
"#,
    );
}

#[test]
fn static_iv() {
    example(
        "static-iv",
        r#"
import java.security.SecureRandom;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.IvParameterSpec;

class Vault {
  private static final byte[] IV = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16};
  private final SecureRandom random = new SecureRandom();

  void specs() {
    Object a = new IvParameterSpec(new byte[16]); // want "the initialization vector is an array of zeros"
    Object b = new IvParameterSpec(IV); // want "the initialization vector is a constant"
    Object c = new GCMParameterSpec(128, "0123456789ab".getBytes()); // want "is a constant"
    byte[] zeros = new byte[12];
    Object d = new GCMParameterSpec(128, zeros); // want "is an array of zeros"
    byte[] fresh = new byte[12];
    random.nextBytes(fresh);
    Object e = new GCMParameterSpec(128, fresh);
  }

  Object given(byte[] iv) {
    return new IvParameterSpec(iv);
  }
}
"#,
    );
}

#[test]
fn fixed_secure_seed() {
    example(
        "fixed-secure-seed",
        r#"
import java.security.SecureRandom;

class Tokens {
  void make(byte[] entropy) {
    SecureRandom a = new SecureRandom("seed".getBytes()); // want "a `SecureRandom` is seeded with a constant"
    SecureRandom b = new SecureRandom();
    b.setSeed(42L); // want "seeded with a constant"
    b.setSeed(entropy);
    SecureRandom c = new SecureRandom(entropy);
  }
}
"#,
    );
}

#[test]
fn small_key() {
    example(
        "small-key",
        r#"
import java.security.KeyPairGenerator;
import java.security.spec.RSAKeyGenParameterSpec;
import javax.crypto.KeyGenerator;

class Keys {
  void make(KeyPairGenerator given) throws Exception {
    KeyPairGenerator rsa = KeyPairGenerator.getInstance("RSA");
    rsa.initialize(1024); // want "a 1024-bit RSA key is too short"
    KeyPairGenerator strong = KeyPairGenerator.getInstance("RSA");
    strong.initialize(3072);
    KeyGenerator aes = KeyGenerator.getInstance("AES");
    aes.init(64); // want "a 64-bit AES key is too short"
    given.initialize(512);
    Object spec = new RSAKeyGenParameterSpec(512, RSAKeyGenParameterSpec.F4); // want "a 512-bit RSA key"
  }
}
"#,
    );
}

#[test]
fn old_tls_version() {
    example(
        "old-tls-version",
        r#"
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;

class Client {
  void connect(SSLSocket socket) throws Exception {
    SSLContext a = SSLContext.getInstance("TLSv1"); // want "`TLSv1` is an outdated protocol version"
    SSLContext b = SSLContext.getInstance("TLS");
    SSLContext c = SSLContext.getInstance("TLSv1.3");
    socket.setEnabledProtocols(new String[] {"TLSv1.2", "TLSv1.1"}); // want "`TLSv1.1` is an outdated"
    socket.setEnabledProtocols(new String[] {"TLSv1.2", "TLSv1.3"});
  }
}
"#,
    );
}

#[test]
fn predictable_secret() {
    example(
        "predictable-secret",
        r#"
import java.util.Random;

class Accounts {
  private final Random jitter = new Random();

  String resetToken() {
    Random random = new Random(); // want "`java.util.Random` is used for `resetToken`, which reads like a secret"
    return Long.toHexString(random.nextLong());
  }

  void shuffle(int[] cards) {
    Random random = new Random();
    int salt = (int) (Math.random() * 1000); // want "`Math.random()` is used for `salt`"
  }

  long backoff() {
    return jitter.nextInt(100);
  }
}
"#,
    );
}

#[test]
fn trust_all_certificates() {
    example(
        "trust-all-certificates",
        r#"
import java.security.cert.CertificateException;
import java.security.cert.X509Certificate;
import javax.net.ssl.X509TrustManager;

class TrustEverything implements X509TrustManager {
  public void checkClientTrusted(X509Certificate[] chain, String authType) {} // want "`checkClientTrusted` accepts every certificate chain"

  public void checkServerTrusted(X509Certificate[] chain, String authType) { // want "`checkServerTrusted` accepts every certificate chain"
    return;
  }

  public X509Certificate[] getAcceptedIssuers() {
    return new X509Certificate[0];
  }
}

class Pinned implements X509TrustManager {
  public void checkClientTrusted(X509Certificate[] chain, String authType) throws CertificateException {
    throw new CertificateException("clients are not accepted");
  }

  public void checkServerTrusted(X509Certificate[] chain, String authType) throws CertificateException {
    verify(chain);
  }

  void verify(X509Certificate[] chain) {}

  public X509Certificate[] getAcceptedIssuers() {
    return new X509Certificate[0];
  }
}
"#,
    );
}

#[test]
fn hostname_unchecked() {
    example(
        "hostname-unchecked",
        r#"
import javax.net.ssl.HostnameVerifier;
import javax.net.ssl.HttpsURLConnection;
import javax.net.ssl.SSLSession;
import org.apache.http.conn.ssl.NoopHostnameVerifier;

class Connections {
  void open(HttpsURLConnection connection) {
    connection.setHostnameVerifier((host, session) -> true); // want "this hostname verifier accepts every host"
    connection.setHostnameVerifier((host, session) -> host.equals("api.internal"));
    HttpsURLConnection.setDefaultHostnameVerifier(NoopHostnameVerifier.INSTANCE); // want "accepts every host"
    Object noop = new NoopHostnameVerifier(); // want "accepts every host"
  }
}

class AnyHost implements HostnameVerifier {
  public boolean verify(String host, SSLSession session) { // want "accepts every host"
    return true;
  }
}
"#,
    );
}

#[test]
fn xml_external_entities() {
    example(
        "xml-external-entities",
        r#"
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.parsers.SAXParserFactory;
import javax.xml.stream.XMLInputFactory;

class Parsers {
  Object open() throws Exception {
    DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance(); // want "this `DocumentBuilderFactory` resolves external entities"
    return factory.newDocumentBuilder();
  }

  Object hardened() throws Exception {
    DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
    factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
    return factory.newDocumentBuilder();
  }

  Object stax() {
    XMLInputFactory inputs = XMLInputFactory.newFactory(); // want "this `XMLInputFactory` resolves"
    return inputs;
  }

  SAXParserFactory handedOn() {
    return SAXParserFactory.newInstance();
  }
}
"#,
    );
}

#[test]
fn unfiltered_deserialization() {
    example(
        "unfiltered-deserialization",
        r#"
import java.beans.XMLDecoder;
import java.io.InputStream;
import java.io.ObjectInputFilter;
import java.io.ObjectInputStream;

class Loader {
  Object load(InputStream in) throws Exception {
    ObjectInputStream objects = new ObjectInputStream(in); // want "this `ObjectInputStream` builds objects of any class"
    return objects.readObject();
  }

  Object filtered(InputStream in, ObjectInputFilter filter) throws Exception {
    ObjectInputStream objects = new ObjectInputStream(in);
    objects.setObjectInputFilter(filter);
    return objects.readObject();
  }

  Object xml(InputStream in) {
    return new XMLDecoder(in).readObject(); // want "this `XMLDecoder` builds objects"
  }
}
"#,
    );
}

#[test]
fn sql_concatenation() {
    example(
        "sql-concatenation",
        r#"
import java.sql.Connection;
import java.sql.Statement;

class Users {
  private static final String TABLE = "users";

  void find(Connection connection, Statement statement, String name, int id) throws Exception {
    statement.executeQuery("SELECT * FROM users WHERE name = '" + name + "'"); // want "`executeQuery` runs SQL built from strings and values"
    statement.executeQuery("SELECT * FROM " + TABLE);
    String sql = "DELETE FROM users WHERE id = " + id;
    statement.executeUpdate(sql); // want "`executeUpdate` runs SQL built"
    connection.prepareStatement(String.format("select * from %s where id = ?", name)); // want "`prepareStatement` runs SQL"
    connection.prepareStatement("SELECT * FROM users WHERE id = ?");
    statement.execute("echo " + name);
  }
}
"#,
    );
}

#[test]
fn command_concatenation() {
    example(
        "command-concatenation",
        r#"
import java.util.List;

class Shell {
  void run(String host, String file) throws Exception {
    Runtime.getRuntime().exec("ping -c 1 " + host); // want "a command is built from strings and values"
    Runtime.getRuntime().exec(new String[] {"ping", "-c", "1", host});
    new ProcessBuilder("sh", "-c", "cat " + file).start(); // want "a command is built"
    new ProcessBuilder(List.of("bash", "-c", "rm " + file)).start(); // want "a command is built"
    new ProcessBuilder("cat", file).start();
  }
}
"#,
    );
}

#[test]
fn hardcoded_password() {
    example(
        "hardcoded-password",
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

#[test]
fn world_writable() {
    example(
        "world-writable",
        r#"
import java.io.File;
import java.nio.file.attribute.PosixFilePermission;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Set;

class Files {
  void share(File file) {
    Object open = PosixFilePermissions.fromString("rwxrwxrwx"); // want "every user of the machine is allowed to write this file"
    Object owner = PosixFilePermissions.fromString("rw-r--r--");
    Set<PosixFilePermission> perms = Set.of(PosixFilePermission.OTHERS_WRITE); // want "every user"
    file.setWritable(true, false); // want "every user"
    file.setWritable(true, true);
    file.setWritable(true);
  }
}
"#,
    );
}

#[test]
fn cookie_not_secure() {
    example(
        "cookie-sent-over-http",
        r#"
import javax.servlet.http.Cookie;
import javax.servlet.http.HttpServletResponse;

class Sessions {
  void login(HttpServletResponse response, String id) {
    Cookie plain = new Cookie("session", id); // want "this cookie is also sent over unencrypted connections"
    plain.setPath("/");
    response.addCookie(plain);
    Cookie secure = new Cookie("session", id);
    secure.setSecure(true);
    response.addCookie(secure);
    Cookie off = new Cookie("theme", "dark"); // want "this cookie is also sent"
    off.setSecure(false);
    response.addCookie(off);
    response.addCookie(new Cookie("lang", "en")); // want "this cookie is also sent"
  }

  Cookie make(String id) {
    Cookie handedOn = new Cookie("session", id);
    return handedOn;
  }
}
"#,
    );
}

#[test]
fn cookie_script_readable() {
    example(
        "cookie-script-readable",
        r#"
import javax.servlet.http.Cookie;
import javax.servlet.http.HttpServletResponse;

class Sessions {
  void login(HttpServletResponse response, String id) {
    Cookie plain = new Cookie("session", id); // want "scripts in the page can read this cookie"
    plain.setSecure(true);
    response.addCookie(plain);
    Cookie hidden = new Cookie("session", id);
    hidden.setHttpOnly(true);
    response.addCookie(hidden);
  }
}
"#,
    );
}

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
fn cors_any_origin() {
    example(
        "cors-any-origin",
        r#"
import javax.servlet.http.HttpServletResponse;

class Web {
  void configure(Cors config, Registry registry, HttpServletResponse response) {
    config.addAllowedOrigin("*"); // want "every origin is allowed to read responses across sites"
    config.addAllowedOrigin("https://app.example.net");
    registry.addMapping("/api/**").allowedOrigins("*"); // want "every origin"
    response.setHeader("Access-Control-Allow-Origin", "*"); // want "every origin"
    response.setHeader("Cache-Control", "*");
  }

  @CrossOrigin(origins = "*") // want "every origin"
  void open() {}

  @CrossOrigin(origins = "https://app.example.net")
  void closed() {}
}
"#,
    );
}

#[test]
fn json_class_names() {
    example(
        "json-chosen-class",
        r#"
import com.fasterxml.jackson.annotation.JsonTypeInfo;
import com.fasterxml.jackson.databind.ObjectMapper;

class Json {
  void setUp(ObjectMapper mapper) {
    mapper.enableDefaultTyping(); // want "the JSON input decides which class is created"
  }

  @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) // want "the JSON input decides"
  abstract static class Shape {}

  @JsonTypeInfo(use = JsonTypeInfo.Id.NAME)
  abstract static class Named {}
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
fn accessibility_override() {
    example(
        "accessibility-override",
        r#"
import java.lang.reflect.Field;

class Peek {
  Object read(Field field, Object target) throws Exception {
    field.setAccessible(true); // want "reflection is allowed to bypass access modifiers here"
    field.setAccessible(false);
    return field.get(target);
  }
}
"#,
    );
}

#[test]
fn dynamic_class_loading() {
    example(
        "dynamic-class-loading",
        r#"
class Plugins {
  Object load(String name) throws Exception {
    Class.forName("org.postgresql.Driver");
    return Class.forName(name); // want "the class to load is chosen at run time"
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
