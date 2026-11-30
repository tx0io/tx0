//! The rules on Spring, JPA and the `JUnit` lifecycle: proxies, beans, injection, entities
//! and request bindings.

mod common;

use common::example;

#[test]
fn actuator_open_to_all() {
    example(
        "actuator-open-to-all",
        r#"
import org.springframework.boot.actuate.autoconfigure.security.servlet.EndpointRequest;
import org.springframework.boot.actuate.health.HealthEndpoint;
import org.springframework.security.config.annotation.web.builders.HttpSecurity;

class Security {
  void configure(HttpSecurity http) throws Exception {
    http.authorizeHttpRequests(auth -> auth
        .requestMatchers(EndpointRequest.toAnyEndpoint()).permitAll() // want "every request may reach every actuator endpoint"
        .requestMatchers("/actuator/**").permitAll() // want "every actuator endpoint (`/actuator/**`)"
        .requestMatchers("/actuator/env").permitAll() // want "the actuator endpoint `env`"
        .requestMatchers(EndpointRequest.to("heapdump")).permitAll() // want "the actuator endpoint `heapdump`"
        .requestMatchers("/actuator/health", "/actuator/info").permitAll()
        .requestMatchers(EndpointRequest.to(HealthEndpoint.class)).permitAll()
        .requestMatchers(EndpointRequest.toAnyEndpoint().excluding("env")).hasRole("ADMIN")
        .requestMatchers(EndpointRequest.toAnyEndpoint().excluding("env", "heapdump")).permitAll()
        .requestMatchers("/actuator/environment-report").permitAll()
        .requestMatchers("/actuator/**").hasRole("OPS")
        .anyRequest().authenticated());
  }
}
"#,
    );
}

#[test]
fn self_call_skips_proxy() {
    example(
        "self-call-skips-proxy",
        r#"
import org.springframework.scheduling.annotation.Async;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;

@Service
class Orders {
  private Orders self;

  void place(String id) {
    save(id); // want "the `@Transactional` of the called method does not apply"
    this.notifyLater(id); // want "runs synchronously on the calling thread"
    self.save(id);
    helper(id);
  }

  @Transactional
  void batch(String id) {
    save(id);
    audit(id); // want "joins the caller's transaction"
  }

  @Transactional
  public void save(String id) {}

  @Transactional(propagation = Propagation.REQUIRES_NEW)
  public void audit(String id) {}

  @Async
  public void notifyLater(String id) {}

  @Transactional
  private void helper(String id) {}

  void overloaded() {
    load(); // want "does not apply"
    load(1);
  }

  @Transactional
  public void load() {}

  public void load(int n) {}

  void runner() {
    Runnable r = () -> save("x"); // want "does not apply"
    new Thread(new Runnable() {
      public void run() {
        save("y");
      }
    });
  }
}

@Transactional
class AllTransactional {
  void a() {
    b();
  }

  @Transactional(readOnly = true)
  public void b() {}
}
"#,
    );
}

#[test]
fn bean_method_called_directly() {
    example(
        "bean-method-called-directly",
        r#"
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Scope;
import org.springframework.stereotype.Component;

@Configuration(proxyBeanMethods = false)
class Lite {
  @Bean
  Object pool() {
    return new Object();
  }

  @Bean
  Object client() {
    return wrap(pool()); // want "creates another object instead of returning the bean"
  }

  @Bean
  @Scope("prototype")
  Object task() {
    return new Object();
  }

  @Bean
  Object runner() {
    return wrap(task());
  }

  static Object wrap(Object o) {
    return o;
  }
}

@Configuration
class Full {
  @Bean
  Object pool() {
    return new Object();
  }

  @Bean
  Object client() {
    return pool();
  }
}

@Component
class Parts {
  @Bean
  Object codec() {
    return new Object();
  }

  Object use() {
    return this.codec(); // want "creates another object"
  }
}
"#,
    );
}

#[test]
fn bean_without_usable_constructor() {
    example(
        "bean-without-usable-constructor",
        r#"
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.stereotype.Service;

@Service
class Mailer { // want "cannot tell which of these constructors to use"
  Mailer(String host) {}

  Mailer(String host, int port) {}
}

@Service
class Marked {
  @Autowired
  Marked(String host) {}

  Marked(String host, int port) {}
}

@Service
class WithDefault {
  WithDefault() {}

  WithDefault(String host) {}
}

@Service
class Single {
  Single(String host) {}
}

class Plain {
  Plain(String a) {}

  Plain(int b) {}
}
"#,
    );
}

#[test]
fn eager_collection_fetch() {
    example(
        "eager-collection-fetch",
        r#"
import java.util.List;
import javax.persistence.Entity;
import javax.persistence.FetchType;
import javax.persistence.ManyToOne;
import javax.persistence.OneToMany;

@Entity
class Customer {
  @OneToMany(mappedBy = "customer", fetch = FetchType.EAGER) // want "this `@OneToMany` collection is loaded with every load"
  List<Object> orders;

  @OneToMany(mappedBy = "customer")
  List<Object> invoices;

  @OneToMany(fetch = FetchType.LAZY)
  List<Object> notes;

  @ManyToOne(fetch = FetchType.EAGER)
  Object region;
}
"#,
    );
}

#[test]
fn entity_without_no_arg_constructor() {
    example(
        "entity-without-no-arg-constructor",
        r#"
import javax.persistence.Embeddable;
import javax.persistence.Entity;

@Entity
class Account { // want "this `@Entity` class has no constructor without parameters"
  Account(String name) {}
}

@Embeddable
class Address { // want "this `@Embeddable` class"
  Address(String street) {}

  Address(String street, String city) {}
}

@Entity
class Invoice {
  protected Invoice() {}

  Invoice(String number) {}
}

@Entity
class Note {
  String text;
}

@Entity
abstract class Base {
  Base(String id) {}
}

class Value {
  Value(String v) {}
}
"#,
    );
}

#[test]
fn entity_annotation_of_another_library() {
    example(
        "entity-without-no-arg-constructor",
        r"
import dev.morphia.annotations.Entity;
import javax.persistence.Transient;

@Entity
class Document {
  @Transient
  int cached;

  Document(String id) {}
}
",
    );
}

#[test]
fn field_injection() {
    example(
        "field-injection",
        r#"
import javax.inject.Inject;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.stereotype.Service;

@Service
class Billing {
  @Autowired // want "injected into a field with `@Autowired`"
  private Object repository;

  @Inject // want "with `@Inject`"
  Object clock;

  @Autowired
  static Object shared;

  private final Object mailer;

  Billing(Object mailer) {
    this.mailer = mailer;
  }

  @Autowired
  void setAudit(Object audit) {}
}

class BillingTest {
  @Autowired
  Object billing;
}
"#,
    );
}

#[test]
fn generated_id_equality() {
    example(
        "generated-id-equality",
        r#"
import java.util.Objects;
import javax.persistence.Entity;
import javax.persistence.GeneratedValue;
import javax.persistence.Id;

@Entity
class Order {
  @Id
  @GeneratedValue
  Long id;

  @Override
  public boolean equals(Object o) { // want "`equals` compares the generated `id` without checking that it is set"
    return o instanceof Order other && Objects.equals(id, other.id);
  }

  @Override
  public int hashCode() { // want "`hashCode` uses the generated `id`"
    return Objects.hash(id);
  }
}

@Entity
class Item {
  @Id
  @GeneratedValue
  Long id;

  @Override
  public boolean equals(Object o) {
    return o instanceof Item other && id != null && id.equals(other.getId());
  }

  @Override
  public int hashCode() {
    return getClass().hashCode();
  }

  Long getId() {
    return id;
  }
}

@Entity
class Tag {
  @Id
  String code;

  @Override
  public boolean equals(Object o) {
    return o instanceof Tag other && code.equals(other.code);
  }

  @Override
  public int hashCode() {
    return code.hashCode();
  }
}
"#,
    );
}

#[test]
fn injected_field_in_constructor() {
    example(
        "injected-field-in-constructor",
        r#"
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.stereotype.Component;

@Component
class Report {
  @Autowired
  private Object source;

  @Value("${report.size}")
  private int size;

  @Value("${report.limit:10}")
  private int limit = 10;

  private final String name;
  private final int doubled = size * 2; // want "`size` is injected after construction"

  Report() {
    this.name = source.toString(); // want "`source` is injected after construction, so it is not set yet here"
    int l = limit;
    Runnable later = () -> source.hashCode();
  }

  void use() {
    source.toString();
  }
}

@Component
class Outer {
  @Autowired
  Object service;

  class Inner {
    Inner() {
      service.hashCode();
    }
  }
}

@Component
class Assigned {
  @Autowired
  Object helper;

  Assigned(Object given) {
    helper = given;
    helper.hashCode();
  }
}
"#,
    );
}

#[test]
fn lifecycle_of_other_junit() {
    example(
        "lifecycle-of-other-junit",
        r#"
import org.junit.Before;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

class NewStyleTest {
  @Before // want "`@Before` is from JUnit 4, but the tests of this class run on JUnit 5"
  public void setUp() {}

  @BeforeEach
  void prepare() {}

  @Test
  void works() {}
}
"#,
    );
    example(
        "lifecycle-of-other-junit",
        r#"
import org.junit.After;
import org.junit.Test;
import org.junit.jupiter.api.AfterEach;

class OldStyleTest {
  @AfterEach // want "`@AfterEach` is from JUnit 5, but the tests of this class run on JUnit 4"
  public void cleanUp() {}

  @After
  public void tearDown() {}

  @Test
  public void works() {}
}
"#,
    );
}

#[test]
fn optional_primitive_parameter() {
    example(
        "optional-primitive-parameter",
        r#"
import java.util.Optional;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestHeader;
import org.springframework.web.bind.annotation.RequestParam;

class Pages {
  @GetMapping("/items")
  String list(
      @RequestParam(required = false) int page, // want "`int` cannot be null, so a request without this optional `@RequestParam` value fails"
      @RequestParam(value = "size", required = false, defaultValue = "20") int size,
      @RequestParam(required = false) Integer offset,
      @RequestParam(required = false) boolean all,
      @RequestHeader(name = "X-Count", required = false) long count, // want "`long` cannot be null"
      @RequestParam(required = false) Optional<Integer> limit,
      @RequestParam int depth) {
    return "";
  }
}
"#,
    );
}

#[test]
fn session_attributes_never_cleared() {
    example(
        "session-attributes-never-cleared",
        r#"
import org.springframework.stereotype.Controller;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.SessionAttributes;
import org.springframework.web.bind.support.SessionStatus;

@Controller
@SessionAttributes("order") // want "these session attributes are never removed"
class OrderForm {
  @PostMapping("/order")
  String submit(Object order) {
    return "done";
  }
}

@Controller
@SessionAttributes("cart")
class CartForm {
  @PostMapping("/cart")
  String submit(Object cart, SessionStatus status) {
    status.setComplete();
    return "done";
  }
}
"#,
    );
}

#[test]
fn value_without_placeholder() {
    example(
        "value-without-placeholder",
        r##"
import org.springframework.beans.factory.annotation.Value;
import org.springframework.core.io.Resource;

class Settings {
  @Value("app.timeout") // want "this injects the text `app.timeout` itself; a property is read with `${app.timeout}`"
  int timeout;

  @Value("mail.sender-address") // want "injects the text"
  String sender;

  @Value("${app.timeout}")
  int real;

  @Value("#{systemProperties['user.home']}")
  String home;

  @Value("example.com")
  String host;

  @Value("schema.sql")
  Resource schema;

  @Value("plain")
  String word;

  @Value("Hello. World")
  String text;
}
"##,
    );
}

#[test]
fn lifecycle_of_other_junit_with_extension() {
    example(
        "lifecycle-of-other-junit",
        r#"
import org.junit.Rule;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.extension.ExtendWith;
import org.junit.rules.TemporaryFolder;

@ExtendWith(RuleSupport.class)
class SupportedTest {
  @Rule
  public TemporaryFolder folder = new TemporaryFolder();

  @Test
  void works() {}
}

class UnsupportedTest {
  @Rule // want "`@Rule` is from JUnit 4"
  public TemporaryFolder folder = new TemporaryFolder();

  @Test
  void works() {}
}
"#,
    );
}

#[test]
fn query_in_loop() {
    example(
        "query-in-loop",
        r#"
import com.fasterxml.jackson.databind.ObjectMapper;
import java.util.List;
import org.springframework.stereotype.Service;

@Service
class Orders {
  private final CustomerRepository customers;
  private final OrderMapper orderMapper;
  private final ObjectMapper json;

  Orders(CustomerRepository customers, OrderMapper orderMapper, ObjectMapper json) {
    this.customers = customers;
    this.orderMapper = orderMapper;
    this.json = json;
  }

  void report(List<Order> orders) {
    for (Order o : customers.findAllOrders()) {
      customers.findById(o.customerId()); // want "this query runs once for every element of the loop"
      customers.getReferenceById(o.customerId());
      json.getTypeFactory();
    }
    orders.forEach(o -> orderMapper.selectLines(o.id())); // want "once for every element"
    int i = 0;
    while (i < orders.size()) {
      customers.save(orders.get(i));
      i++;
    }
    customers.findById(1L);
  }

  record Order(long id, long customerId) {}
}
"#,
    );
}

#[test]
fn lifecycle_method_shape() {
    example(
        "lifecycle-method-shape",
        r#"
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

class ServerTest {
  @BeforeAll // want "JUnit 5 requires this method to return `void`"
  static boolean start() {
    return true;
  }

  @AfterAll
  static void stop() {}

  @BeforeEach // want "JUnit 5 requires this method not to be `static`"
  static void reset() {}

  @BeforeEach
  private void clear() {}

  @BeforeAll
  void perClass() {}

  @Test
  void works() {}
}
"#,
    );
    example(
        "lifecycle-method-shape",
        r#"
import org.junit.Before;
import org.junit.BeforeClass;
import org.junit.Test;

public class LegacyTest {
  @BeforeClass // want "JUnit 4 requires this method to be `public static`"
  public void init() {}

  @Before // want "JUnit 4 requires this method to be `public`"
  void setUp() {}

  @Test // want "JUnit 4 requires this method not to be `static`"
  public static void works() {}

  @Test // want "JUnit 4 requires this method to return `void`"
  public int counted() {
    return 1;
  }

  @Test
  public void fine() {}
}
"#,
    );
}

#[test]
fn checked_exception_commits() {
    example(
        "checked-exception-commits",
        r#"
import java.io.IOException;
import org.springframework.transaction.annotation.Transactional;

class Imports {
  @Transactional
  void load(String path) throws IOException { // want "Spring commits the transaction when this checked `IOException` is thrown"
  }

  @Transactional
  void parse(String text) throws ImportFailed { // want "checked `ImportFailed`"
  }

  @Transactional(rollbackFor = IOException.class)
  void safe(String path) throws IOException {}

  @Transactional
  void unchecked(String path) throws IllegalStateException {}

  void plain(String path) throws IOException {}
}

class ImportFailed extends Exception {}

@Transactional(rollbackFor = Exception.class)
class Settled {
  public void run() throws Exception {}
}

@Transactional
class Unsettled {
  public void run() throws Exception {} // want "checked `Exception`"

  void internal() throws Exception {}
}
"#,
    );
}

#[test]
fn duplicate_bean_name() {
    example(
        "duplicate-bean-name",
        r#"
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Profile;

@Configuration
class Beans {
  @Bean
  Object client() {
    return new Object();
  }

  @Bean("client") // want "a bean named `client` is already defined"
  Object otherClient() {
    return new Object();
  }

  @Bean(name = {"pool", "mainPool"})
  Object pool() {
    return new Object();
  }

  @Bean // want "a bean named `mainPool`"
  Object mainPool() {
    return new Object();
  }

  @Bean
  @Profile("dev")
  Object dataSource() {
    return new Object();
  }

  @Bean(name = "dataSource")
  @Profile("prod")
  Object productionDataSource() {
    return new Object();
  }
}
"#,
    );
}

#[test]
fn broken_method_source() {
    example(
        "broken-method-source",
        r#"
import java.util.stream.Stream;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.MethodSource;

class PriceTest {
  @ParameterizedTest
  @MethodSource("prices") // want "the class declares no method `prices` for this source"
  void positive(int price) {}

  @ParameterizedTest
  @MethodSource("amounts") // want "`amounts` is not static"
  void rounded(int amount) {}

  @ParameterizedTest
  @MethodSource("values")
  void works(int value) {}

  @ParameterizedTest
  @MethodSource("com.example.Data#values")
  void external(int value) {}

  @ParameterizedTest
  @MethodSource
  void sameName(int value) {}

  Stream<Integer> amounts() {
    return Stream.of(1);
  }

  static Stream<Integer> values() {
    return Stream.of(1);
  }

  static Stream<Integer> sameName() {
    return Stream.of(1);
  }
}

class InheritedTest extends BaseCases {
  @ParameterizedTest
  @MethodSource("fromBase")
  void inherited(int value) {}
}

class BaseCases {}

@SessionScoped
class ComposedTest {
  @ParameterizedTest
  @MethodSource("modes")
  void locked(int mode) {}

  Stream<Integer> modes() {
    return Stream.of(1);
  }
}
"#,
    );
}
