//! Rules that suggest a feature or a method of a later Java, under the release a build file
//! names.

mod common;

use tx0_rule::testing::{Setup, run_as};

/// The findings of the rule `name` on `text`, for a build file that compiles for `release`.
fn on(name: &str, release: Option<&str>, text: &str) -> Vec<tx0_diagnostics::Finding> {
    let rule = common::rule(name);
    let setup = Setup { path: "A.java", project: release, ..Setup::default() };
    run_as(&tx0_java_rules::pack_with(Vec::new()), rule.as_ref(), text, &setup).findings
}

/// Checks that the rule finds `count` things in `text` without a known release and from
/// `release` on, and nothing for the release before it and for Java 5 and 8.
fn from(name: &str, release: u32, count: usize, text: &str) {
    for known in [None, Some(release.to_string()), Some("25".to_owned())] {
        assert_eq!(on(name, known.as_deref(), text).len(), count, "{name} under {known:?}");
    }
    for older in [release - 1, 8.min(release - 1), 5] {
        assert!(on(name, Some(&older.to_string()), text).is_empty(), "{name} under {older}");
    }
}

#[test]
fn features_of_later_releases() {
    from(
        "instanceof-then-cast",
        16,
        1,
        "class S {\n  double f(Object s) {\n    if (s instanceof C) {\n      C c = (C) s;\n      return c.r;\n    }\n    return 0;\n  }\n}\nclass C { double r; }\n",
    );
    from(
        "data-class-as-record",
        16,
        1,
        "final class P {\n  private final int x;\n  P(int x) {\n    this.x = x;\n  }\n  int x() {\n    return x;\n  }\n}\n",
    );
    from(
        "concatenated-lines",
        15,
        1,
        "class Q {\n  String a = \"select *\\n\" + \"from t\\n\" + \"where x = 1\";\n}\n",
    );
    from("deprecated-without-details", 9, 1, "class O {\n  @Deprecated\n  void run() {}\n}\n");
    from(
        "stacked-case-labels",
        14,
        1,
        "class L {\n  int run(int a) {\n    switch (a) {\n      case 1:\n      case 2:\n        return 1;\n      default:\n        return 0;\n    }\n  }\n}\n",
    );
    from(
        "mergeable-catches",
        7,
        1,
        "import java.io.IOException;\nimport java.sql.SQLException;\n\nclass Io {\n  void run() {\n    try {\n      work();\n    } catch (IOException e) {\n      fail(e);\n    } catch (SQLException e) {\n      fail(e);\n    }\n  }\n  void work() throws Exception {}\n  void fail(Exception e) {}\n}\n",
    );
    from(
        "anonymous-functional-class",
        8,
        1,
        "class A {\n  Runnable a = new Runnable() {\n    public void run() {\n      System.out.println(\"run\");\n    }\n  };\n}\n",
    );
    from(
        "thread-local-subclass",
        8,
        1,
        "class T {\n  ThreadLocal<StringBuilder> a = new ThreadLocal<StringBuilder>() {\n    protected StringBuilder initialValue() {\n      return new StringBuilder();\n    }\n  };\n}\n",
    );
    from(
        "map-check-then-put",
        8,
        1,
        "import java.util.Map;\n\nclass M {\n  void run(Map<String, String> map, String key) {\n    if (!map.containsKey(key)) {\n      map.put(key, \"v\");\n    }\n  }\n}\n",
    );
}

/// joda-time compiles for Java 1.5: no diamond and no `List.sort`, which its safe fixes
/// wrote. Where the release is not known, the fixes stay, since Java 8 has both.
#[test]
fn safe_fixes_of_java_7_and_8_follow_the_release() {
    let diamond = "import java.util.ArrayList;\nimport java.util.List;\n\nclass R {\n  List<String> names = new ArrayList<String>();\n}\n";
    from("diamond", 7, 1, diamond);
    assert!(on("diamond", None, diamond)[0].fix.is_some());
    let sort = "import java.util.Collections;\nimport java.util.List;\n\nclass S {\n  void run(List<String> items) {\n    Collections.sort(items);\n  }\n}\n";
    from("static-list-sort", 8, 1, sort);
    assert!(on("static-list-sort", None, sort)[0].fix.is_some());
    let charset =
        "import java.nio.charset.Charset;\n\nclass C {\n  Charset c = Charset.forName(\"UTF-8\");\n}\n";
    from("charset-by-name", 7, 1, charset);
}

/// `isEmpty()` is on `String` since Java 6, and on other character sequences since 15.
#[test]
fn emptiness_of_character_sequences() {
    let text = "class E {\n  boolean run(String name, StringBuilder out) {\n    return name.length() == 0 || out.length() == 0;\n  }\n}\n";
    assert_eq!(on("size-compared-for-emptiness", Some("15"), text).len(), 2);
    assert_eq!(on("size-compared-for-emptiness", None, text).len(), 2);
    assert_eq!(on("size-compared-for-emptiness", Some("8"), text).len(), 1);
}

/// Since Java 18 the default charset is UTF-8 on every machine (JEP 400).
#[test]
fn platform_charset_before_java_18() {
    let text = "class T {\n  byte[] run(String text) {\n    return text.getBytes();\n  }\n}\n";
    for release in [None, Some("8"), Some("17")] {
        assert_eq!(on("platform-charset", release, text).len(), 1, "under {release:?}");
    }
    for release in ["18", "21", "25"] {
        assert!(on("platform-charset", Some(release), text).is_empty(), "under {release}");
    }
}
