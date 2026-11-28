mod common;

use common::project_example;

#[test]
fn undeclared_method_call() {
    project_example(
        "undeclared-method-call",
        &[
            (
                "src/store/Store.java",
                r"
package store;

public class Store {
  public void put(String key, String value) {}

  public String get(String key) {
    return null;
  }

  public void log(String format, Object... args) {}

  protected void flush() {}

  public static Store open() {
    return new Store();
  }
}
",
            ),
            (
                "src/store/Cache.java",
                r#"
package store;

public class Cache extends Store {
  public void evict(String key) {}

  void refresh() {
    flush();
    evict("a");
    compact(); // want "`Cache` has no method `compact`"
    this.put("a", "b");
    this.remove("a"); // want "`Cache` has no method `remove`"
    super.flush();
    super.evict("a"); // want "the supertypes of `Cache` has no method `evict`"
    toString();
  }
}
"#,
            ),
            (
                "src/app/Main.java",
                r#"
package app;

import java.util.List;
import store.Cache;
import store.Store;

class Main {
  private final Cache cache = new Cache();

  void run(Store store, List<String> names) {
    store.put("k", "v");
    store.get("k", "default"); // want "no method `get` of `Store` takes 2 arguments; it takes 1"
    store.fetch("k"); // want "`Store` has no method `fetch`"
    store.log("x");
    store.log("x %s %s", 1, 2);
    cache.evict("k");
    cache.get("k");
    cache.hashCode();
    new Cache().evict("k");
    new Cache().drop(); // want "`Cache` has no method `drop`"
    Store.open();
    Store.create(); // want "`Store` has no method `create`"
    names.whatever();
    helper();
    missing(); // want "`Main` has no method `missing`"
    Runnable r = new Runnable() {
      public void run() {
        anything();
      }
    };
  }

  void helper() {}

  static class Inner {
    void call() {
      helper();
      nothing(); // want "`Main.Inner` or the classes around it has no method `nothing`"
    }
  }
}
"#,
            ),
            (
                "src/app/Statics.java",
                r"
package app;

import static java.util.Objects.requireNonNull;

class Statics {
  void call(Object o) {
    requireNonNull(o);
  }
}
",
            ),
        ],
    );
}

#[test]
fn stubs_and_static_imports_are_left_alone() {
    project_example(
        "undeclared-method-call",
        &[
            // A stub of a JDK type lists only what the project compiles against.
            (
                "stub/java/lang/invoke/MethodHandle.java",
                r"
package java.lang.invoke;

public abstract class MethodHandle {}
",
            ),
            (
                "src/app/Handles.java",
                r"
package app;

import java.lang.invoke.MethodHandle;

class Handles {
  Object call(MethodHandle handle) throws Throwable {
    return handle.invokeExact(1);
  }
}
",
            ),
            // With a static import on demand, `Metrics` may be a field of `MetricsInfo`.
            (
                "src/app/MetricsInfo.java",
                r"
package app;

enum MetricsInfo {
  Metrics;

  String description() {
    return name();
  }
}
",
            ),
            (
                "src/app/Metrics.java",
                r"
package app;

import static app.MetricsInfo.*;

class Metrics {
  String label() {
    return Metrics.description();
  }
}
",
            ),
        ],
    );
}
