//! The rules on platform and framework code that syntax and imports show: Android, the AWS
//! SDK, Spring Security, enterprise beans, JPA and security settings.

mod common;

use common::example;

#[test]
fn broadcast_without_permission() {
    example(
        "broadcast-to-any-app",
        r#"
import android.content.Context;
import android.content.Intent;

class Sender {
  void run(Context context, Intent intent) {
    context.sendBroadcast(intent); // want "any app can receive"
    context.sendBroadcast(intent, null); // want "any app can receive"
    context.sendBroadcast(intent, "com.example.PERMISSION");
  }
}
"#,
    );
}

#[test]
fn receiver_without_permission() {
    example(
        "receiver-without-permission",
        r#"
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.IntentFilter;

class Listener {
  void run(Context context, BroadcastReceiver receiver, IntentFilter filter) {
    context.registerReceiver(receiver, filter); // want "any app can send"
    context.registerReceiver(receiver, filter, "com.example.PERMISSION", null);
  }
}
"#,
    );
}

#[test]
fn keystore_key_without_authentication() {
    example(
        "keystore-key-usable-unattended",
        r#"
import android.security.keystore.KeyGenParameterSpec;

class Keys {
  Object run() {
    Object a = new KeyGenParameterSpec.Builder("a", 3).setKeySize(256).build(); // want "without the user authenticating"
    Object b = new KeyGenParameterSpec.Builder("b", 3).setUserAuthenticationRequired(true).build();
    return a;
  }
}
"#,
    );
}

#[test]
fn biometric_without_crypto() {
    example(
        "biometric-without-crypto",
        r#"
class Login {
  void run(BiometricPrompt prompt, Object info, Object crypto) {
    prompt.authenticate(info); // want "not bound to a key"
    prompt.authenticate(info, crypto);
  }
  interface BiometricPrompt {
    void authenticate(Object info);
    void authenticate(Object info, Object crypto);
  }
}
"#,
    );
}

#[test]
fn hardcoded_database_key() {
    example(
        "hardcoded-database-key",
        r#"
class Store {
  void run(Helper helper, String key) {
    helper.getWritableDatabase("s3cret"); // want "written into the code"
    helper.getWritableDatabase(key);
  }
  interface Helper {
    Object getWritableDatabase(String key);
  }
}
"#,
    );
}

#[test]
fn persistent_device_identifier() {
    example(
        "hardware-identifier-read",
        r#"
import android.provider.Settings;
import android.telephony.TelephonyManager;

class Ids {
  String run(TelephonyManager phone, android.content.ContentResolver resolver) {
    String a = phone.getDeviceId(); // want "tracks the device"
    String b = Settings.Secure.getString(resolver, Settings.Secure.ANDROID_ID); // want "tracks the device"
    return a + b;
  }
}
"#,
    );
}

#[test]
fn exact_alarm() {
    example(
        "precise-alarm-wakeup",
        r#"
import android.app.AlarmManager;

class Alarms {
  void run(AlarmManager alarms, long at, Object intent) {
    alarms.setExact(0, at, null); // want "exact time"
    alarms.set(0, at, null);
  }
}
"#,
    );
}

#[test]
fn raw_location_updates() {
    example(
        "raw-location-updates",
        r#"
class Where {
  void run(LocationManager manager, Object listener) {
    manager.requestLocationUpdates("gps", 1000, 0, listener); // want "fused location provider"
  }
  interface LocationManager {
    void requestLocationUpdates(String p, long t, float d, Object l);
  }
}
"#,
    );
}

#[test]
fn gyroscope_sensor() {
    example(
        "gyroscope-request",
        r#"
class Motion {
  int run() {
    return Sensor.TYPE_GYROSCOPE; // want "costs more power"
  }
  static class Sensor {
    static final int TYPE_GYROSCOPE = 4;
  }
}
"#,
    );
}

#[test]
fn high_priority_bluetooth() {
    example(
        "high-priority-bluetooth",
        r#"
class Radio {
  void run(Gatt gatt) {
    gatt.requestConnectionPriority(Gatt.CONNECTION_PRIORITY_HIGH); // want "keeps the radio busy"
    gatt.requestConnectionPriority(Gatt.CONNECTION_PRIORITY_BALANCED);
  }
  interface Gatt {
    int CONNECTION_PRIORITY_HIGH = 1;
    int CONNECTION_PRIORITY_BALANCED = 0;
    void requestConnectionPriority(int p);
  }
}
"#,
    );
}

#[test]
fn high_frame_rate() {
    example(
        "frame-rate-above-sixty",
        r#"
class Frames {
  void run(Surface surface) {
    surface.setFrameRate(120f, 0); // want "costs power on every frame"
    surface.setFrameRate(60f, 0);
  }
  interface Surface {
    void setFrameRate(float rate, int compatibility);
  }
}
"#,
    );
}

#[test]
fn sensor_without_unregister() {
    example(
        "sensor-without-unregister",
        r#"
class Steps {
  void run(SensorManager sensors, Object listener, Object sensor) {
    sensors.registerListener(listener, sensor, 3); // want "never unregistered"
  }
  interface SensorManager {
    void registerListener(Object l, Object s, int rate);
  }
}
"#,
    );
}

#[test]
fn aws_client_without_region() {
    example(
        "aws-client-without-region",
        r#"
import software.amazon.awssdk.regions.Region;
import software.amazon.awssdk.services.s3.S3Client;

class Clients {
  void run() {
    S3Client a = S3Client.builder().build(); // want "looks up its region"
    S3Client b = S3Client.builder().region(Region.EU_WEST_1).build();
    S3Client c = S3Client.create(); // want "looks up its region"
  }
}
"#,
    );
}

#[test]
fn aws_client_without_credentials() {
    example(
        "aws-client-without-credentials",
        r#"
import software.amazon.awssdk.services.s3.S3Client;

class Clients {
  void run(Object provider) {
    S3Client a = S3Client.builder().build(); // want "default chain"
    S3Client b = S3Client.builder().credentialsProvider(null).build();
  }
}
"#,
    );
}

#[test]
fn client_built_per_invocation() {
    example(
        "client-built-per-invocation",
        r#"
import software.amazon.awssdk.services.s3.S3Client;

class Handler implements RequestHandler<String, String> {
  private final S3Client shared = S3Client.create();
  public String handleRequest(String input, Object context) {
    S3Client client = S3Client.builder().build(); // want "on every invocation"
    return input;
  }
}
"#,
    );
}

#[test]
fn synchronous_lambda_invoke() {
    example(
        "synchronous-lambda-invoke",
        r#"
class Handler implements RequestHandler<String, String> {
  public String handleRequest(String input, Object context) {
    Object a = InvokeRequest.builder().functionName("other").build(); // want "waits for the other function"
    Object b = InvokeRequest.builder().functionName("other").invocationType("Event").build();
    return input;
  }
}
"#,
    );
}

#[test]
fn hardcoded_region_name() {
    example(
        "hardcoded-region-name",
        r#"
class Regions2 {
  void run(Object builder) {
    Object a = Region.of("us-east-1"); // want "written as a string"
  }
}
"#,
    );
}

#[test]
fn long_term_aws_credentials() {
    example(
        "static-aws-key-pair",
        r#"
class Creds {
  void run(String id, String secret) {
    Object a = AwsBasicCredentials.create(id, secret); // want "stay valid until revoked"
    Object b = new BasicAWSCredentials(id, secret); // want "stay valid until revoked"
  }
}
"#,
    );
}

#[test]
fn custom_crypto_algorithm() {
    example(
        "homemade-crypto-class",
        r#"
import java.security.MessageDigest;

class MyDigest extends MessageDigest { // want "its own cryptographic algorithm"
  MyDigest() { super("my"); }
  protected void engineUpdate(byte b) {}
  protected void engineUpdate(byte[] b, int o, int l) {}
  protected byte[] engineDigest() { return new byte[0]; }
  protected void engineReset() {}
}
"#,
    );
}

#[test]
fn shadowed_request_matcher() {
    example(
        "shadowed-request-matcher",
        r#"
class Security {
  void run(Http http) {
    http.authorizeRequests().antMatchers("/**").permitAll().antMatchers("/admin/**").hasRole("ADMIN"); // want "already takes every request"
    http.authorizeRequests().antMatchers("/admin/**").hasRole("ADMIN").anyRequest().permitAll();
  }
  interface Http {
    Http authorizeRequests();
    Http antMatchers(String p);
    Http anyRequest();
    Http permitAll();
    Http hasRole(String r);
  }
}
"#,
    );
}

#[test]
fn template_escaping_off() {
    example(
        "template-escaping-off",
        r#"
class Templates {
  void run(Compiler compiler) {
    compiler.escapeHTML(false); // want "without HTML escaping"
    compiler.escapeHTML(true);
  }
  interface Compiler {
    Compiler escapeHTML(boolean on);
  }
}
"#,
    );
}

#[test]
fn xml_comments_kept() {
    example(
        "xml-comments-kept",
        r#"
class Saml {
  void run(Pool pool) {
    pool.setIgnoreComments(false); // want "split signed values"
  }
  interface Pool {
    void setIgnoreComments(boolean b);
  }
}
"#,
    );
}

#[test]
fn version_header() {
    example(
        "version-header",
        r#"
class Headers {
  void run(Response response) {
    response.setHeader("X-Powered-By", "Example/1.0"); // want "announces the server software"
    response.setHeader("Cache-Control", "no-store");
  }
  interface Response {
    void setHeader(String n, String v);
  }
}
"#,
    );
}

#[test]
fn unlimited_upload_size() {
    example(
        "unlimited-upload-size",
        r#"
class Uploads {
  void run(Resolver resolver) {
    resolver.setMaxUploadSize(-1); // want "any size"
    resolver.setMaxUploadSize(10485760);
  }
  interface Resolver {
    void setMaxUploadSize(long size);
  }
}
"#,
    );
}

#[test]
fn user_not_found_revealed() {
    example(
        "user-not-found-revealed",
        r#"
class Auth {
  void run(Provider provider) {
    provider.setHideUserNotFoundExceptions(false); // want "distinguishable"
  }
  interface Provider {
    void setHideUserNotFoundExceptions(boolean b);
  }
}
"#,
    );
}

#[test]
fn always_granting_decision() {
    example(
        "always-granting-decision",
        r#"
import org.springframework.security.access.AccessDecisionVoter;
import org.springframework.security.access.PermissionEvaluator;

class Voter implements AccessDecisionVoter<Object> {
  public int vote(Object a, Object o, Object c) { // want "grants every request"
    return ACCESS_GRANTED;
  }
}
class Evaluator implements PermissionEvaluator {
  public boolean hasPermission(Object a, Object t, Object p) {
    return t != null;
  }
}
"#,
    );
}

#[test]
fn finalizer_attack_surface() {
    example(
        "finalizer-attack-surface",
        r#"
public class Account {
  public Account(String owner) { // want "finalizer can capture"
    if (owner == null) {
      throw new IllegalArgumentException();
    }
  }
}
public final class Sealed {
  public Sealed(String owner) {
    if (owner == null) {
      throw new IllegalArgumentException();
    }
  }
}
"#,
    );
}

#[test]
fn unbounded_archive_entries() {
    example(
        "unbounded-archive-entries",
        r#"
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

class Unzip {
  void run(ZipInputStream zip) throws Exception {
    ZipEntry entry;
    while ((entry = zip.getNextEntry()) != null) { // want "without a size check"
      copy(entry);
    }
  }
  void bounded(ZipInputStream zip) throws Exception {
    ZipEntry entry;
    while ((entry = zip.getNextEntry()) != null) {
      if (entry.getSize() > 1000) {
        break;
      }
    }
  }
  void copy(ZipEntry e) {}
}
"#,
    );
}

#[test]
fn thread_in_enterprise_bean() {
    example(
        "thread-in-enterprise-bean",
        r#"
import javax.ejb.Stateless;

@Stateless
class Bean {
  synchronized void a() {} // want "container manages"
  void b() {
    new Thread(() -> {}).start(); // want "container manages"
  }
}
"#,
    );
}

#[test]
fn mixed_persistence_access() {
    example(
        "mixed-persistence-access",
        r#"
@Entity
class Customer {
  @Id
  private long id;
  private String name;
  @Column(name = "full_name")
  public String getName() { // want "provider ignores these annotations"
    return name;
  }
}
"#,
    );
}

#[test]
fn entity_as_request_body() {
    example(
        "entity-as-request-body",
        r#"
@Entity
class User {
  long id;
  String role;
}
class Users {
  @PostMapping("/users")
  void create(@RequestBody User user) {} // want "bound straight onto an entity"
}
"#,
    );
}
