//! The rules on time, regular expressions, metrics and smaller idioms of this round.

mod common;
mod fixes;

use std::fmt::Write as _;

use common::example;
use tx0_diagnostics::Applicability::Unsafe;

#[test]
fn now_without_zone() {
    example(
        "now-without-zone",
        r#"
import java.time.Clock;
import java.time.Instant;
import java.time.LocalDate;

class Today {
  void run(Clock clock) {
    LocalDate a = LocalDate.now(); // want "default zone"
    LocalDate b = LocalDate.now(clock);
    Instant c = Instant.now();
  }
}
"#,
    );
}

#[test]
fn roundabout_current_time() {
    let text = r#"
import java.time.Instant;
import java.util.Date;

class Clock2 {
  void run() {
    Instant a = Instant.ofEpochMilli(System.currentTimeMillis()); // want "in one call"
    Date b = new Date(System.currentTimeMillis()); // want "in one call"
  }
}
"#;
    example("roundabout-current-time", text);
    let (out, applicabilities) = fixes::fixed("roundabout-current-time", text);
    assert!(out.contains("Instant a = Instant.now();") && out.contains("Date b = new Date();"), "{out}");
    assert_eq!(applicabilities, vec![Unsafe, Unsafe]);
}

#[test]
fn local_time_duration() {
    example(
        "local-time-duration",
        r#"
import java.time.Duration;
import java.time.Instant;
import java.time.LocalDateTime;

class Elapsed {
  void run(LocalDateTime start, Instant a, Instant b) {
    Duration d = Duration.between(start, LocalDateTime.now()); // want "daylight saving"
    Duration e = Duration.between(a, b);
  }
}
"#,
    );
}

#[test]
fn unknown_time_zone_id() {
    example(
        "unknown-time-zone-id",
        r#"
import java.util.TimeZone;

class Zones {
  void run() {
    TimeZone a = TimeZone.getTimeZone("UTC+2"); // want "silently becomes GMT"
    TimeZone b = TimeZone.getTimeZone("CEST"); // want "silently becomes GMT"
    TimeZone c = TimeZone.getTimeZone("utc"); // want "silently becomes GMT"
    TimeZone d = TimeZone.getTimeZone("Europe/Berlin");
    TimeZone e = TimeZone.getTimeZone("GMT+2");
  }
}
"#,
    );
}

#[test]
fn month_as_number() {
    example(
        "month-as-number",
        r#"
import java.time.LocalDate;

class Months {
  boolean run(LocalDate date) {
    boolean a = date.getMonthValue() == 3; // want "would name this value"
    boolean b = date.getDayOfWeek().getValue() == 1; // want "would name this value"
    return a || b;
  }
}
"#,
    );
}

#[test]
fn float_compare_by_operators() {
    example(
        "float-compare-by-operators",
        r#"
class Prices {
  int compare(double a, double b) {
    return a < b ? -1 : a > b ? 1 : 0; // want "orders NaN"
  }
  int byCount(int a, int b) {
    return a < b ? -1 : a > b ? 1 : 0;
  }
}
"#,
    );
}

#[test]
fn regex_control_escape_range() {
    example(
        "regex-control-escape-range",
        r#"
import java.util.regex.Pattern;

class Controls {
  Pattern a = Pattern.compile("\\ca"); // want "does not stand for a control character"
  Pattern b = Pattern.compile("\\cA");
}
"#,
    );
}

#[test]
fn regex_verbose_construct() {
    example(
        "regex-long-form-shorthand",
        r#"
import java.util.regex.Pattern;

class Verbose {
  Pattern a = Pattern.compile("[0-9]+"); // want "`[0-9]` is"
  Pattern b = Pattern.compile("ab{0,1}"); // want "`{0,1}` is `?`"
  Pattern c = Pattern.compile("\\d+");
}
"#,
    );
}

#[test]
fn complex_regex() {
    example(
        "complex-regex",
        r#"
import java.util.regex.Pattern;

class Complex {
  Pattern a = Pattern.compile("((a|b|c)+(d|e|f)*[g-h]?(i(j(k|l)+)*)+|m|n|o|p)+(q|r)*[s-t]+"); // want "scores more than 20"
  Pattern b = Pattern.compile("[a-z]+");
}
"#,
    );
}

#[test]
fn regex_without_canonical_equivalence() {
    example(
        "regex-without-canonical-equivalence",
        "import java.util.regex.Pattern;\n\nclass Accents {\n  Pattern a = Pattern.compile(\"caf\u{e9}\"); // want \"decomposed forms\"\n  Pattern b = Pattern.compile(\"caf\u{e9}\", Pattern.CANON_EQ);\n  Pattern c = Pattern.compile(\"cafe\");\n}\n",
    );
}

#[test]
fn reluctant_any_before_delimiter() {
    example(
        "reluctant-any-before-delimiter",
        r#"
import java.util.regex.Pattern;

class Quotes {
  Pattern a = Pattern.compile("\"(.*?)\""); // want "negated class"
  Pattern b = Pattern.compile("\"([^\"]*)\"");
}
"#,
    );
}

#[test]
fn posix_class_without_unicode() {
    example(
        "posix-class-without-unicode",
        r#"
import java.util.regex.Pattern;

class Letters {
  Pattern a = Pattern.compile("\\p{Alpha}+"); // want "ASCII only"
  Pattern b = Pattern.compile("\\p{Alpha}+", Pattern.UNICODE_CHARACTER_CLASS);
  Pattern c = Pattern.compile("\\p{L}+");
}
"#,
    );
}

#[test]
fn grapheme_in_regex_class() {
    example(
        "grapheme-in-regex-class",
        "import java.util.regex.Pattern;\n\nclass Marks {\n  Pattern a = Pattern.compile(\"[e\u{301}]\"); // want \"splits a character\"\n  Pattern b = Pattern.compile(\"[\u{e9}]\");\n}\n",
    );
}

#[test]
fn repeated_alternation_overflow() {
    example(
        "repeated-alternation-overflow",
        r#"
import java.util.regex.Pattern;

class Stack {
  Pattern a = Pattern.compile("(a|b)*"); // want "overflow the stack"
  Pattern b = Pattern.compile("[ab]*");
  Pattern c = Pattern.compile("(ab|cd)*");
}
"#,
    );
}

#[test]
fn unknown_group_name() {
    example(
        "unknown-group-name",
        r#"
import java.util.regex.Matcher;
import java.util.regex.Pattern;

class Groups {
  String run(String text) {
    Matcher m = Pattern.compile("(?<year>\\d{4})-(?<month>\\d{2})").matcher(text);
    m.find();
    String a = m.group("yaer"); // want "no pattern of this method"
    return a + m.group("month");
  }
}
"#,
    );
}

#[test]
fn regex_compiled_in_loop() {
    example(
        "regex-compiled-in-loop",
        r#"
import java.util.List;
import java.util.regex.Pattern;

class Loops {
  void run(List<String> lines) {
    for (String line : lines) {
      boolean a = line.matches("\\d+"); // want "compiled again"
      String[] b = line.split(",");
    }
  }
}
"#,
    );
}

#[test]
fn long_inner_class() {
    let mut body = String::new();
    for i in 0..26 {
        let _ = writeln!(body, "    int f{i};");
    }
    let text = format!(
        "class Outer {{\n  class Inner {{ // want \"more than 25 lines\"\n{body}  }}\n  class Small {{\n    int x;\n  }}\n}}\n"
    );
    example("long-inner-class", &text);
}

#[test]
fn brain_method() {
    let mut body = String::new();
    for i in 0..20 {
        let _ = write!(body, "    if (a > {i}) {{\n      b++;\n    }}\n");
    }
    body.push_str("    for (int i = 0; i < a; i++) {\n      while (b > 0) {\n        if (b > 1) {\n          if (b > 2) {\n            b--;\n          }\n        }\n        b--;\n      }\n    }\n");
    let text = format!(
        "class Big {{\n  int run(int a) {{ // want \"long, branchy and deeply nested\"\n    int b = 0;\n{body}    return b;\n  }}\n}}\n"
    );
    example("brain-method", &text);
}

#[test]
fn switch_group_local_scope() {
    example(
        "switch-group-local-scope",
        r#"
class Cases {
  int run(int a) {
    switch (a) {
      case 1:
        int b = 2;
        return b;
      case 2:
        b = 3; // want "belongs to an earlier case"
        return b;
      default:
        return 0;
    }
  }
}
"#,
    );
}

#[test]
fn null_safe_equals_by_hand() {
    let text = r#"
class Same {
  boolean run(Object a, Object b) {
    return a == null ? b == null : a.equals(b); // want "`Objects.equals`"
  }
}
"#;
    example("null-safe-equals-by-hand", text);
    let (out, _) = fixes::fixed("null-safe-equals-by-hand", text);
    assert!(out.contains("return java.util.Objects.equals(a, b);"), "{out}");
}

#[test]
fn redundant_range_check() {
    example(
        "overlapping-bounds",
        r#"
class Ranges {
  boolean run(int x) {
    boolean a = x > 5 && x > 3; // want "decides alone"
    boolean b = x < 3 || x <= 5; // want "decides alone"
    boolean c = x > 3 && x < 5;
    return a || b || c;
  }
}
"#,
    );
}

#[test]
fn narrowing_compound_assignment() {
    example(
        "narrowing-compound-assignment",
        r#"
class Sums {
  void run(int total, short small, int delta, double half) {
    total += half; // want "narrows the value"
    small += delta; // want "narrows the value"
    small += 1;
    total += delta;
  }
}
"#,
    );
}

#[test]
fn loop_as_replace_all() {
    example(
        "loop-as-replace-all",
        r#"
import java.util.List;

class Upper {
  void run(List<String> items) {
    for (int i = 0; i < items.size(); i++) { // want "`List.replaceAll`"
      items.set(i, items.get(i).trim());
    }
  }
}
"#,
    );
}

#[test]
fn loop_as_stream() {
    example(
        "loop-as-stream",
        r#"
import java.util.ArrayList;
import java.util.List;

class Filter {
  List<String> run(List<String> items) {
    List<String> out = new ArrayList<>();
    for (String s : items) { // want "as a stream would"
      if (!s.isEmpty()) {
        out.add(s.trim());
      }
    }
    for (String s : items) {
      out.add(s);
      System.out.println(s);
    }
    return out;
  }
}
"#,
    );
}

#[test]
fn conditional_common_call() {
    example(
        "conditional-common-call",
        r#"
class Logs {
  String run(boolean ok, String a, String b, int x) {
    return ok ? format(a, x) : format(b, x); // want "only one argument depends"
  }
  String other(boolean ok, String a, String b) {
    return ok ? format(a, 1) : format(b, 2);
  }
  String format(String s, int x) { return s; }
}
"#,
    );
}

#[test]
fn nested_field_hides_outer() {
    example(
        "nested-field-hides-outer",
        r#"
class Outer {
  int size;
  class Inner {
    int size; // want "enclosing class has a field"
    int count;
  }
}
"#,
    );
}

#[test]
fn class_in_interface() {
    example(
        "class-in-interface",
        r#"
interface Shape {
  class Helper { // want "inside an interface"
  }
  enum Kind { ROUND }
}
"#,
    );
}

#[test]
fn hashed_enum_collection() {
    example(
        "hashed-enum-collection",
        r#"
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;

enum Color { RED, GREEN }

class Palette {
  Set<Color> a = new HashSet<>(); // want "EnumSet or EnumMap"
  Map<Color, String> b = new HashMap<Color, String>(); // want "EnumSet or EnumMap"
  Set<String> c = new HashSet<>();
}
"#,
    );
}

#[test]
fn clone_override() {
    example(
        "clone-method-declared",
        r#"
class Point implements Cloneable {
  public Point clone() { // want "overrides clone"
    return this;
  }
}
"#,
    );
}

#[test]
fn map_check_then_put() {
    example(
        "map-check-then-put",
        r#"
import java.util.Map;

class Cache {
  void run(Map<String, String> map, String key) {
    if (!map.containsKey(key)) { // want "checks and writes in one call"
      map.put(key, "v");
    }
    if (map.get(key) == null) { // want "checks and writes in one call"
      map.put(key, "w");
    }
    if (!map.containsKey(key)) {
      map.put("other", "v");
    }
  }
}
"#,
    );
}

#[test]
fn several_loggers() {
    example(
        "several-loggers",
        r#"
class Service {
  private static final Logger LOG = null;
  private static final Logger AUDIT = null; // want "already declares a logger"
  interface Logger {}
}
"#,
    );
}

#[test]
fn digest_in_field() {
    example(
        "digest-in-field",
        r#"
import java.security.MessageDigest;

class Hasher {
  private MessageDigest digest; // want "mix their input"
  private static final String NAME = "SHA-256";
}
"#,
    );
}

#[test]
fn instance_state_under_static_lock() {
    example(
        "class-wide-lock-for-instance-field",
        r#"
class Counter {
  private static final Object LOCK = new Object();
  private int count;
  void add() {
    synchronized (LOCK) {
      count = count + 1; // want "lock all instances share"
    }
  }
  void own() {
    synchronized (this) {
      count = 0;
    }
  }
}
"#,
    );
}

#[test]
fn static_method_hides() {
    example(
        "static-method-hides",
        r#"
class Parent {
  static Parent make() { return new Parent(); }
}
class Child extends Parent {
  static Parent make() { return new Child(); } // want "hides one of the superclass"
  static Child other() { return new Child(); }
}
"#,
    );
    // The superclass is a library class of the same simple name, not this one.
    example(
        "static-method-hides",
        r"
public class StringUtils extends org.apache.commons.lang3.StringUtils {
  public static String nvl(String a, String b) { return a == null ? b : a; }
}
",
    );
    example(
        "static-method-hides",
        r"
class Files {
  static class FileUtil {
    static String name(String path) { return path; }
  }
  static class Other extends cn.example.FileUtil {
    static String name(String path) { return path; }
  }
}
",
    );
}
