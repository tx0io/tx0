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

fun global() {
    HttpsURLConnection.setDefaultHostnameVerifier { _, _ -> true } // want "the hostname verifier accepts every host"
    val legacy = SSLSocketFactory.ALLOW_ALL_HOSTNAME_VERIFIER // want "this hostname verifier accepts every host"
    val apache = NoopHostnameVerifier.INSTANCE // want "this hostname verifier accepts every host"
    val strict = DefaultHostnameVerifier()
}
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

fun room(db: SupportSQLiteDatabase, name: String, table: String) {
    db.query("SELECT * FROM users WHERE name = '$name'") // want "the query passed to `query`"
    val query = SimpleSQLiteQuery("SELECT * FROM users WHERE name = '" + name + "'") // want "the query passed to `SimpleSQLiteQuery`"
    db.query(SimpleSQLiteQuery("SELECT * FROM users WHERE name = ?", arrayOf(name)))
    db.query("SELECT * FROM $TABLE")
    db.query("SELECT COUNT(*) FROM $table")
    db.query("SELECT * FROM a JOIN b ON a.id = ${Tables.B_ID} WHERE x LIKE ? ESCAPE '$ESCAPE'")
    cache.query("users named $name")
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
    let (text, applicabilities) = common::fixed(
        "webview-debugging-enabled",
        "fun f() = WebView.setWebContentsDebuggingEnabled(true)\n",
    );
    assert_eq!(text, "fun f() = WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)\n");
    assert_eq!(applicabilities, [tx0_diagnostics::Applicability::Unsafe]);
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

#[test]
fn cookie_without_secure_flag() {
    example(
        "cookie-sent-over-http",
        r#"
fun session(id: String, response: Response) {
    val cookie = javax.servlet.http.Cookie("session", id)
    cookie.setSecure(false) // want "the cookie is set without `Secure`"
    cookie.secure = false // want "the cookie is set without `Secure`"
    response.cookies.append(Cookie("session", id, secure = false)) // want "the cookie is set without `Secure`"
    response.cookies.append(Cookie("session", id, secure = true))
    settings.secure = false
}
"#,
    );
}

#[test]
fn cookie_readable_by_scripts() {
    example(
        "cookie-readable-by-scripts",
        r#"
fun session(id: String) {
    val cookie = javax.servlet.http.Cookie("session", id)
    cookie.setHttpOnly(false) // want "the cookie is set without `HttpOnly`"
    val other = Cookie("session", id, httpOnly = false) // want "the cookie is set without `HttpOnly`"
    cookie.isHttpOnly = true
}
"#,
    );
}

#[test]
fn cors_allows_any_origin() {
    example(
        "cors-allows-any-origin",
        r#"
fun Application.module() {
    install(CORS) {
        anyHost() // want "every origin may send cross-origin requests"
        allowHost("example.com")
    }
}

fun handle(response: HttpServletResponse) {
    response.setHeader("Access-Control-Allow-Origin", "*") // want "every origin may send cross-origin requests"
    response.setHeader("Access-Control-Allow-Origin", "https://example.com")
}
"#,
    );
}

#[test]
fn few_key_derivation_iterations() {
    example(
        "few-key-derivation-iterations",
        r#"
fun derive(password: CharArray, salt: ByteArray) {
    val weak = PBEKeySpec(password, salt, 1000, 256) // want "1000 iterations make the derived key cheap to brute-force"
    val strong = PBEKeySpec(password, salt, 600_000, 256)
}
"#,
    );
}

#[test]
fn constant_salt() {
    example(
        "constant-salt",
        r#"
fun derive(password: CharArray, salt: ByteArray) {
    val a = PBEKeySpec(password, "pepper".toByteArray(), 600000, 256) // want "the salt is written in the code"
    val b = PBEKeySpec(password, byteArrayOf(1, 2, 3, 4), 600000, 256) // want "the salt is written in the code"
    val c = PBEKeySpec(password, salt, 600000, 256)
}
"#,
    );
}

#[test]
fn zip_entry_path_traversal() {
    example(
        "zip-entry-path-traversal",
        r#"
fun unpack(zip: ZipInputStream, target: File) {
    var entry = zip.nextEntry
    while (entry != null) {
        val file = File(target, entry.name) // want "the entry name can contain `../`"
        file.outputStream().use { zip.copyTo(it) }
        entry = zip.nextEntry
    }
}

fun unpackSafely(zip: ZipInputStream, target: File) {
    val entry = zip.nextEntry
    val file = File(target, entry.name)
    require(file.canonicalPath.startsWith(target.canonicalPath))
}
"#,
    );
}

#[test]
fn secret_written_to_log() {
    example(
        "secret-written-to-log",
        r#"
fun login(user: String, password: String, accessToken: String, tokenType: String) {
    Log.d("auth", "login $user with $password") // want "`password` is written to the log"
    logger.info("token: {}", accessToken) // want "`accessToken` is written to the log"
    logger.info("type: {}", tokenType)
    Log.d("auth", "login $user")
    Log.d("auth", "token length ${accessToken.length}")
    Log.d("auth", "token missing: ${accessToken == null}, blank: ${password.isBlank()}")
    Log.d("auth", "token ${accessToken.take(4)}") // want "`accessToken` is written to the log"
}
"#,
    );
}

#[test]
fn webview_mixed_content() {
    example(
        "webview-mixed-content",
        r#"
fun setup(view: WebView) {
    view.settings.mixedContentMode = WebSettings.MIXED_CONTENT_ALWAYS_ALLOW // want "the web view loads plain HTTP content"
    view.settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
}
"#,
    );
}

#[test]
fn webview_ignores_certificate_errors() {
    example(
        "webview-ignores-certificate-errors",
        r#"
class Client : WebViewClient() {
    override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
        handler.proceed() // want "certificate errors are ignored"
    }
}

class StrictClient : WebViewClient() {
    override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
        handler.cancel()
    }
}

class AskingClient : WebViewClient() {
    override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
        AlertDialog.Builder(context)
            .setMessage("Trust this certificate?")
            .setPositiveButton("Trust") { _, _ -> handler?.proceed() }
            .setNegativeButton("Cancel") { _, _ -> handler?.cancel() }
            .setOnKeyListener(DialogInterface.OnKeyListener { dialog, keyCode, event ->
                if (keyCode == KeyEvent.KEYCODE_BACK) {
                    handler.cancel()
                    dialog.dismiss()
                    return@OnKeyListener true
                }
                false
            })
            .show()
    }
}

class ListenerClient : WebViewClient() {
    override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
        dialog.onAnswer(object : Answer {
            override fun yes() = handler.proceed()
            override fun no() = handler.cancel()
        })
    }
}

class DecidingClient : WebViewClient() {
    override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
        if (BuildConfig.DEBUG) handler.proceed() else handler.cancel() // want "certificate errors are ignored"
    }
}

class LaterClient : WebViewClient() {
    override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
        view.post { handler.proceed() } // want "certificate errors are ignored"
    }
}

class OtherHandlerClient : WebViewClient() {
    override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
        ask { handler.proceed() } // want "certificate errors are ignored"
        other.cancel()
    }
}
"#,
    );
}

#[test]
fn geolocation_granted_to_every_origin() {
    example(
        "geolocation-granted-to-every-origin",
        r#"
class Chrome : WebChromeClient() {
    override fun onGeolocationPermissionsShowPrompt(origin: String, callback: GeolocationPermissions.Callback) {
        callback.invoke(origin, true, false) // want "every origin is given the device location"
    }
}

class CarefulChrome : WebChromeClient() {
    override fun onGeolocationPermissionsShowPrompt(origin: String, callback: GeolocationPermissions.Callback) {
        if (origin == TRUSTED) callback.invoke(origin, true, false) else callback.invoke(origin, false, false)
    }
}
"#,
    );
}

#[test]
fn insecure_temp_file() {
    example(
        "insecure-temp-file",
        r#"
fun scratch() {
    val file = createTempFile("data") // want "`createTempFile` of `kotlin.io` may create a file other users can read"
    val dir = createTempDir() // want "`createTempDir` of `kotlin.io`"
    val safe = File.createTempFile("data", ".tmp")
}
"#,
    );
    example(
        "insecure-temp-file",
        r#"
import kotlin.io.path.createTempFile

fun scratch() {
    val file = createTempFile("data")
}
"#,
    );
}

#[test]
fn sha1prng_secure_random() {
    example(
        "sha1prng-secure-random",
        r#"
fun random() {
    val a = SecureRandom.getInstance("SHA1PRNG") // want "`SHA1PRNG` can give predictable numbers"
    val b = SecureRandom.getInstanceStrong()
    val c = SecureRandom()
}
"#,
    );
}

#[test]
fn rsa_without_oaep() {
    example(
        "rsa-without-oaep",
        r#"
fun ciphers() {
    val a = Cipher.getInstance("RSA") // want "`RSA` encrypts with RSA without OAEP padding"
    val b = Cipher.getInstance("RSA/ECB/PKCS1Padding") // want "without OAEP padding"
    val c = Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding")
    val d = Cipher.getInstance("AES/GCM/NoPadding")
}
"#,
    );
}

#[test]
fn predictable_random_for_secret() {
    example(
        "predictable-random-for-secret",
        r#"
fun issue(): String {
    val token = Random().nextLong().toString() // want "`token` is drawn from a predictable generator"
    val resetPassword = Random.nextInt(100000, 999999) // want "`resetPassword` is drawn from a predictable generator"
    val delay = Random.nextInt(100)
    val nonce = SecureRandom().nextLong()
    return token + resetPassword + delay + nonce
}
"#,
    );
}

#[test]
fn hardcoded_ip_address() {
    example(
        "hardcoded-ip-address",
        r#"
val server = "203.0.113.7" // want "the address `203.0.113.7` is written in the code"
val api = "http://198.51.100.20:8080/v1" // want "the address `198.51.100.20`"
val local = "127.0.0.1"
val lan = "192.168.1.10"
val version = "1.2.3"
"#,
    );
}

#[test]
fn biometric_without_crypto_object() {
    example(
        "biometric-without-crypto-object",
        r#"
import androidx.biometric.BiometricPrompt

class Unlock(private val biometricPrompt: BiometricPrompt, private val cipher: Cipher) {
    fun unlock(info: BiometricPrompt.PromptInfo) {
        biometricPrompt.authenticate(info) // want "biometric authentication without a `CryptoObject` unlocks no key"
        biometricPrompt.authenticate(info, BiometricPrompt.CryptoObject(cipher))
        session.authenticate(info)
        authenticationPrompt.authenticate(cipher)
    }
}
"#,
    );
}

#[test]
fn broadcast_without_permission() {
    example(
        "broadcast-without-permission",
        r#"
import android.content.Context
import android.content.Intent

class Notifier(private val context: Context) {
    fun announce(token: String) {
        val intent = Intent("com.example.LOGGED_IN")
        intent.putExtra("token", token)
        context.sendBroadcast(intent) // want "the broadcast can be received by any app that asks for its action"
        context.sendBroadcast(Intent("com.example.PING"), null) // want "any app"
        context.sendBroadcast(Intent("com.example.PING"), "com.example.permission.RECEIVE")
        val targeted = Intent("com.example.LOGGED_IN")
        targeted.setPackage("com.example.partner")
        context.sendBroadcast(targeted)
        context.sendBroadcast(Intent(context, Receiver::class.java))
        context.sendBroadcast(Intent("x").apply { setPackage(context.packageName) })
        localBroadcastManager.sendBroadcast(Intent("com.example.LOCAL"))
        context.sendBroadcast(Intent(context, providerClass).apply { action = "x" })
        val made = Factory.createIntent(context)
        context.sendBroadcast(made)
        context.sendBroadcast(Intent(Intent.ACTION_VIEW).putExtra("token", token)) // want "any app"
    }

    fun forward(intent: Intent) {
        context.sendBroadcast(intent)
    }
}
"#,
    );
}

#[test]
fn csrf_protection_disabled() {
    example(
        "csrf-protection-disabled",
        r#"
import org.springframework.security.config.annotation.web.builders.HttpSecurity

class Security {
    fun chain(http: HttpSecurity) {
        http {
            csrf { disable() } // want "CSRF protection is turned off"
        }
        http.csrf { it.disable() } // want "CSRF protection is turned off"
        http.csrf().disable() // want "CSRF protection is turned off"
        http.csrf(AbstractHttpConfigurer::disable) // want "CSRF protection is turned off"
        http.csrf { it.ignoringRequestMatchers("/webhook") }
        http.cors { it.disable() }
    }
}
"#,
    );
}

#[test]
fn insecure_build_repository() {
    example(
        "insecure-build-repository",
        r#"
repositories {
    mavenCentral()
    maven("http://repo.example.com/maven2") // want "the repository is reached over plain HTTP"
    maven {
        url = uri("http://nexus.example.com/repository/public") // want "plain HTTP"
        isAllowInsecureProtocol = true // want "plain HTTP is allowed for this repository or build cache"
    }
    maven("https://repo.example.com/maven2")
    maven("http://localhost:8081/repository")
}

val docs = "http://example.com/docs"
"#,
    );
}

#[test]
fn regex_exponential_backtracking() {
    example(
        "regex-exponential-backtracking",
        r#"
val nested = "((a|a)*)?b".toRegex() // want "exponential time on"
val linear = Regex("^[a-z]+(,[a-z]+)*$")
val possessive = Regex("((a|a)*+)?b")
val empty = Regex("(a|a)*")
"#,
    );
}

#[test]
fn request_path_in_file_access() {
    example(
        "request-path-in-file-access",
        r#"
import io.ktor.server.application.ApplicationCall
import org.springframework.web.bind.annotation.RequestParam

class Files(private val root: File) {
    suspend fun download(call: ApplicationCall) {
        val name = call.parameters["name"]!!
        call.respondFile(File(root, name)) // want "the file path comes from the request (`call.parameters"
        val other = call.request.queryParameters["path"] ?: "index.html"
        val stream = FileInputStream("$root/$other") // want "the file path comes from the request"
        val checked = call.parameters["file"]!!
        if (!checked.matches(Regex("[a-z]+\\.txt"))) return
        call.respondFile(File(root, checked))
        val missing = call.parameters["n"]
        if (missing == null) return
        call.respondFile(File(root, missing)) // want "the file path comes from the request"
        val up = File(call.request.path()).parent
    }

    fun read(@RequestParam path: String, @RequestParam size: Int, plain: String): String {
        val a = Paths.get("/data", path) // want "the file path comes from the request (`path`)"
        val b = File(root, size.toString())
        val c = File(root, plain)
        return root.toPath().resolve(path).toString() // want "the file path comes from the request"
    }
}
"#,
    );
}

#[test]
fn open_redirect() {
    example(
        "open-redirect",
        r#"
import io.ktor.server.application.ApplicationCall
import org.springframework.web.bind.annotation.RequestParam

class Login {
    suspend fun done(call: ApplicationCall) {
        call.respondRedirect(call.parameters["next"]!!) // want "the redirect target comes from the request"
        call.respondRedirect("/home")
    }

    fun back(@RequestParam next: String): String {
        return "redirect:$next" // want "the redirect target comes from the request (`next`)"
    }

    fun home(@RequestParam next: String): String {
        if (!next.startsWith("/")) return "redirect:/"
        return "redirect:$next"
    }

    fun view(@RequestParam tab: String): String = "settings/$tab"
}
"#,
    );
}

#[test]
fn request_url_fetched() {
    example(
        "request-url-fetched",
        r#"
import io.ktor.server.application.ApplicationCall

class Proxy(private val client: HttpClient) {
    suspend fun fetch(call: ApplicationCall) {
        val target = call.request.queryParameters["url"]!!
        val body = URL(target).readText() // want "the address comes from the request"
        val page = client.get(target) // want "the address comes from the request"
        val parsed = URL(target)
        val fixed = client.get("https://api.example.com/status")
        val request = Request.Builder().url(target).build() // want "the address comes from the request"
        cache.get(target)
        val wiki = client.request("https://en.wikipedia.org${call.request.uri}")
        val host = client.get("https://${call.parameters["host"]}/status") // want "the address comes from the request"
    }
}
"#,
    );
}

#[test]
fn secret_in_shared_preferences() {
    example(
        "secret-in-shared-preferences",
        r#"
import android.content.SharedPreferences

const val KEY_TOKEN = "access_token"

class Session(private val prefs: SharedPreferences) {
    fun save(password: String, token: String, pushToken: String, name: String) {
        prefs.edit().putString("password", password).apply() // want "the secret `password` is stored in plain preferences"
        prefs.edit().putString(KEY_TOKEN, token).apply() // want "the secret `access_token`"
        prefs.edit().putString("fcm_token", pushToken).apply()
        prefs.edit().putString("user_name", name).apply()
        prefs.edit().putString("password_hint", name).apply()
        prefs.edit { putString("api_secret", token) } // want "the secret `api_secret`"
        prefs.edit { putString("encrypted_secret", token) }
        bundle.putString("password", password)
    }
}
"#,
    );
}

#[test]
fn intent_url_in_webview() {
    example(
        "intent-url-in-webview",
        r#"
class WebActivity : AppCompatActivity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val web = WebView(this)
        web.loadUrl(intent.getStringExtra("url")!!) // want "the web view loads an address from the intent"
        val link = intent.dataString ?: "about:blank"
        web.loadUrl(link) // want "the web view loads an address from the intent"
        val page = getIntent().extras?.getString("page")
        web.loadUrl("$page") // want "the web view loads an address from the intent"
        web.loadUrl("https://help.example.org/${intent.getStringExtra("topic")}")
        val checked = intent.getStringExtra("next") ?: return
        if (!checked.startsWith("https://example.org/")) return
        web.loadUrl(checked)
        val fixed = "https://example.org/"
        web.loadUrl(fixed)
        val nullable = intent.getStringExtra("maybe")
        if (nullable != null) {
            web.loadUrl(nullable) // want "the web view loads an address from the intent"
        }
    }
}
"#,
    );
}
