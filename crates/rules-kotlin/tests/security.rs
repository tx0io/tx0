mod common;

use common::example;

#[test]
fn weak_hash_algorithm() {
    example(
        "broken-digest-algorithm",
        r#"
import java.security.MessageDigest

fun digest(data: ByteArray): ByteArray {
    val md5 = MessageDigest.getInstance("MD5") // want "`MD5` is a broken hash algorithm"
    val sha1 = MessageDigest.getInstance("SHA-1") // want "`SHA-1` is a broken hash algorithm"
    val sha256 = MessageDigest.getInstance("SHA-256")
    return sha256.digest(data)
}
"#,
    );
}

#[test]
fn weak_cipher() {
    example(
        "weak-cipher",
        r#"
import javax.crypto.Cipher

fun ciphers() {
    val a = Cipher.getInstance("DES/CBC/PKCS5Padding") // want "uses a broken algorithm"
    val b = Cipher.getInstance("AES/ECB/PKCS5Padding") // want "uses ECB mode"
    val c = Cipher.getInstance("AES") // want "uses ECB mode"
    val d = Cipher.getInstance("AES/GCM/NoPadding")
}
"#,
    );
}

#[test]
fn constant_initialization_vector() {
    example(
        "constant-initialization-vector",
        r#"
import javax.crypto.spec.IvParameterSpec

fun specs(random: ByteArray) {
    val a = IvParameterSpec(byteArrayOf(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15)) // want "the initialization vector is a constant"
    val b = IvParameterSpec("0000000000000000".toByteArray()) // want "the initialization vector is a constant"
    val c = IvParameterSpec(random)
}
"#,
    );
}

#[test]
fn hardcoded_crypto_key() {
    example(
        "hardcoded-crypto-key",
        r#"
import javax.crypto.spec.SecretKeySpec

fun keys(loaded: ByteArray) {
    val a = SecretKeySpec("my-secret-key-12".toByteArray(), "AES") // want "the key is written in the code"
    val b = SecretKeySpec(loaded, "AES")
}
"#,
    );
}

#[test]
fn trust_all_certificates() {
    example(
        "trust-all-certificates",
        r#"
import java.security.cert.X509Certificate
import javax.net.ssl.X509TrustManager

object TrustAll : X509TrustManager {
    override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) {} // want "`checkClientTrusted` accepts every certificate"
    override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {} // want "`checkServerTrusted` accepts every certificate"
    override fun getAcceptedIssuers(): Array<X509Certificate> = arrayOf()
}

class Pinned(private val delegate: X509TrustManager) : X509TrustManager {
    override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) = delegate.checkClientTrusted(chain, authType)
    override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {
        delegate.checkServerTrusted(chain, authType)
    }
    override fun getAcceptedIssuers(): Array<X509Certificate> = delegate.acceptedIssuers
}
"#,
    );
}

#[test]
fn accept_any_hostname() {
    example(
        "accept-any-hostname",
        r#"
import javax.net.ssl.HostnameVerifier
import javax.net.ssl.SSLSession

val any = HostnameVerifier { _, _ -> true } // want "the hostname verifier accepts every host"
val checked = HostnameVerifier { host, _ -> host == "example.org" }

class AnyHost : HostnameVerifier {
    override fun verify(hostname: String, session: SSLSession): Boolean = true // want "the hostname verifier accepts every host"
}

fun client(builder: OkHttpClient.Builder) = builder.hostnameVerifier { _, _ -> true } // want "the hostname verifier accepts every host"
"#,
    );
}

#[test]
fn weak_tls_version() {
    example(
        "weak-tls-version",
        r#"
import javax.net.ssl.SSLContext

val old = SSLContext.getInstance("TLSv1") // want "`TLSv1` is a broken protocol version"
val ssl = SSLContext.getInstance("SSL") // want "`SSL` is a broken protocol version"
val current = SSLContext.getInstance("TLS")
"#,
    );
}

#[test]
fn command_built_from_strings() {
    example(
        "command-built-from-strings",
        r#"
fun convert(input: String) {
    Runtime.getRuntime().exec("convert $input out.png") // want "the command is built from strings"
    Runtime.getRuntime().exec(arrayOf("convert", input, "out.png"))
    ProcessBuilder("sh", "-c", "rm " + input).start() // want "the command is built from strings"
    ProcessBuilder("rm", input).start()
}
"#,
    );
}

#[test]
fn sql_built_from_strings() {
    example(
        "sql-built-from-strings",
        r#"
fun find(db: SQLiteDatabase, name: String, table: String) {
    db.rawQuery("SELECT * FROM users WHERE name = '$name'", null) // want "the query passed to `rawQuery` is built from strings"
    db.execSQL("DELETE FROM users WHERE name = '" + name + "'") // want "the query passed to `execSQL`"
    db.rawQuery("SELECT * FROM users WHERE name = ?", arrayOf(name))
    db.execSQL("SELECT 1")
    db.execSQL("DELETE FROM $TABLE WHERE " + "id = 1")
    log.execute("running $name")
}
"#,
    );
}

#[test]
fn hardcoded_credential() {
    example(
        "hardcoded-credential",
        r#"
object Config {
    const val DB_PASSWORD = "s3cr3t-Value" // want "`DB_PASSWORD` holds a credential written in the code"
    val apiKey = "AKIA1234567890ABCD" // want "`apiKey` holds a credential"
    val passwordField = "password"
    val password = ""
    val token = System.getenv("TOKEN")
    val passwordHint = "your-password"
}
"#,
    );
}

#[test]
fn seeded_secure_random() {
    example(
        "seeded-secure-random",
        r#"
import java.security.SecureRandom

fun randoms() {
    val a = SecureRandom("seed".toByteArray()) // want "seeded with a constant"
    val secureRandom = SecureRandom()
    secureRandom.setSeed(42) // want "seeded with a constant"
    val b = SecureRandom()
}
"#,
    );
}

#[test]
fn short_rsa_key() {
    example(
        "short-rsa-key",
        r#"
import java.security.KeyPairGenerator

fun keys() {
    val generator = KeyPairGenerator.getInstance("RSA")
    generator.initialize(1024) // want "1024-bit keys are too short"
    val strong = KeyPairGenerator.getInstance("RSA")
    strong.initialize(4096)
    val ec = KeyPairGenerator.getInstance("EC")
    ec.initialize(256)
}
"#,
    );
}

#[test]
fn world_accessible_file() {
    example(
        "world-accessible-file",
        r#"
fun share(file: java.io.File, context: Context) {
    file.setReadable(true, false) // want "`setReadable(true, false)` grants the permission to every user"
    file.setReadable(true, true)
    file.setWritable(true)
    context.openFileOutput("x", Context.MODE_WORLD_READABLE) // want "`MODE_WORLD_READABLE` lets every app access the file"
}
"#,
    );
}

#[test]
fn webview_javascript_enabled() {
    example(
        "webview-javascript-enabled",
        r#"
fun setup(view: WebView) {
    view.settings.javaScriptEnabled = true // want "JavaScript is enabled"
    view.settings.setJavaScriptEnabled(true) // want "JavaScript is enabled"
    view.settings.javaScriptEnabled = false
}
"#,
    );
}

#[test]
fn webview_file_access() {
    example(
        "webview-file-access",
        r#"
fun setup(view: WebView) {
    view.settings.allowFileAccess = true // want "`allowFileAccess` lets web content read local files"
    view.settings.setAllowUniversalAccessFromFileURLs(true) // want "`allowUniversalAccessFromFileURLs` lets"
    view.settings.allowFileAccess = false
}
"#,
    );
}

#[test]
fn webview_debugging_enabled() {
    example(
        "webview-debugging-enabled",
        r#"
fun setup() {
    WebView.setWebContentsDebuggingEnabled(true) // want "web view debugging is on in every build"
    WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
}
"#,
    );
}

#[test]
fn webview_javascript_interface() {
    example(
        "webview-javascript-interface",
        r#"
fun setup(view: WebView, bridge: Bridge) {
    view.addJavascriptInterface(bridge, "app") // want "an object is exposed to every script"
}
"#,
    );
}

#[test]
fn pending_intent_without_mutability() {
    example(
        "pending-intent-without-mutability",
        r#"
fun intents(context: Context, intent: Intent) {
    val a = PendingIntent.getActivity(context, 0, intent, 0) // want "the pending intent does not say whether it is immutable"
    val b = PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT) // want "does not say whether it is immutable"
    val c = PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
    val d = PendingIntent.getService(context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE)
    val e = PendingIntent.getActivity(context, 0, intent, flags())
}
"#,
    );
}

#[test]
fn java_deserialization() {
    example(
        "java-deserialization",
        r#"
import java.io.ObjectInputStream

fun load(input: java.io.InputStream): Any = ObjectInputStream(input).readObject() // want "Java serialization creates whatever classes"
"#,
    );
}

#[test]
fn cleartext_http_url() {
    example(
        "cleartext-http-url",
        r#"
import java.net.URL

val api = URL("http://api.example.com/login") // want "`api.example.com` is reached over unencrypted HTTP"
val local = URL("http://localhost:8080/")
val secure = URL("https://api.example.com/login")
"#,
    );
}

#[test]
fn xml_parser_without_hardening() {
    example(
        "xml-parser-without-hardening",
        r#"
import javax.xml.parsers.DocumentBuilderFactory

fun parse(input: java.io.InputStream) = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(input) // want "the `DocumentBuilderFactory` resolves external entities"
"#,
    );
    example(
        "xml-parser-without-hardening",
        r#"
import javax.xml.parsers.DocumentBuilderFactory

fun parse(input: java.io.InputStream): Any {
    val factory = DocumentBuilderFactory.newInstance()
    factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
    return factory.newDocumentBuilder().parse(input)
}
"#,
    );
}

#[test]
fn shared_external_storage() {
    example(
        "shared-external-storage",
        r#"
fun files(context: Context) {
    val shared = Environment.getExternalStorageDirectory() // want "`getExternalStorageDirectory` is storage shared with every app"
    val own = context.getExternalFilesDir(null)
}
"#,
    );
}
