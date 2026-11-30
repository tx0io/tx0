//! The rules on fields shared between threads: lazy initialization and `volatile` arrays.

mod common;

use common::example;

#[test]
fn lazy_field_published_early() {
    example(
        "lazy-field-published-early",
        r#"
import java.util.HashMap;
import java.util.Map;

class Registry {
  private static volatile Map<String, String> table;
  private static volatile Map<String, String> other;
  private static volatile Map<String, String> third;
  private static final Object LOCK = new Object();

  static Map<String, String> table() {
    if (table == null) {
      synchronized (LOCK) {
        if (table == null) {
          table = new HashMap<>(); // want "`table` is published here, before its setup below is done"
          table.put("a", "b");
        }
      }
    }
    return table;
  }

  static Map<String, String> other() {
    if (other == null) {
      synchronized (LOCK) {
        if (other == null) {
          Map<String, String> fresh = new HashMap<>();
          fresh.put("a", "b");
          other = fresh;
        }
      }
    }
    return other;
  }

  static Map<String, String> third() {
    if (third == null) {
      synchronized (LOCK) {
        if (third == null) {
          third = new HashMap<>();
          System.out.println("created " + third);
        }
      }
    }
    return third;
  }
}
"#,
    );
}

#[test]
fn volatile_array_element_write() {
    example(
        "volatile-array-element-write",
        r#"
class Slots {
  private volatile int[] counts = new int[8];
  private volatile String[] names;
  private int[] plain = new int[8];

  Slots() {
    counts[0] = 1;
  }

  void hit(int i) {
    counts[i]++; // want "this element write is not volatile"
    counts[i] = 0; // want "not volatile"
    plain[i] = 1;
    int[] copy = counts.clone();
    copy[i] = 2;
    counts = copy;
  }

  synchronized void name(int i, String n) {
    names[i] = n;
  }

  int read(int i) {
    return counts[i];
  }
}
"#,
    );
}
