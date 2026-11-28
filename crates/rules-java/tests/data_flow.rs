mod common;

use common::example;

#[test]
fn dead_store() {
    example(
        "dead-store",
        r#"
class Orders {
  int total(Order order, int discount) {
    int sum = order.price(); // want "the value assigned to `sum` here is never read"
    sum = order.price() - discount; // want "the value assigned to `sum` here is never read"
    sum = order.base();
    return sum;
  }

  int literalStart(boolean big) {
    int size = 0;
    if (big) {
      size = 10;
    } else {
      size = 1;
    }
    return size;
  }

  int handled(Reader in) {
    int read = -1;
    try {
      read = in.read();
    } catch (java.io.IOException e) {
      return read;
    }
    return read;
  }

  String last(java.util.List<String> names) {
    String result = names.get(0);
    for (String name : names) {
      result = name;
    }
    return result;
  }

  void captured(Runnable[] out, int n) {
    int base = n * 2;
    out[0] = () -> System.out.println(base);
  }

  int steps(int n) {
    int i = n;
    i++; // want "the value assigned to `i` here is never read"
    i = 3;
    return i;
  }
}
"#,
    );
}

#[test]
fn loop_value_never_read() {
    example(
        "loop-value-never-read",
        r#"
class Work {
  void drain(java.util.Queue<String> queue) {
    int handled = 0;
    while (!queue.isEmpty()) {
      process(queue.poll());
      handled++; // want "`handled` is updated here on each pass, but nothing else reads it"
    }
  }

  int counted(java.util.Queue<String> queue) {
    int handled = 0;
    while (!queue.isEmpty()) {
      process(queue.poll());
      handled++;
    }
    return handled;
  }

  void process(String item) {}
}
"#,
    );
}

#[test]
fn parameter_overwritten_unread() {
    example(
        "parameter-overwritten-unread",
        r#"
class Sizes {
  int width;

  void resize(int width) { // want "the value `width` comes with is replaced before anything reads it"
    width = 100;
    this.width = width;
  }

  void clamp(int height) {
    if (height < 0) {
      height = 0;
    }
    use(height);
  }

  void skip(java.util.List<String> lines) {
    for (String line : lines) { // want "the value `line` comes with is replaced before anything reads it"
      line = "x";
      use(line);
    }
  }

  void use(Object o) {}
}
"#,
    );
}

#[test]
fn constant_condition() {
    example(
        "constant-condition",
        r#"
class Retry {
  static final boolean DEBUG = false;

  void run(Task task) {
    int retries = 3;
    if (task.flaky()) {
      retries = 3;
    }
    if (retries > 3) { // want "`retries > 3` is always false here"
      task.stop();
    }
    if (DEBUG) {
      task.log();
    }
    while (true) {
      if (task.done()) {
        break;
      }
    }
  }

  void loop(Task task) {
    boolean first = true;
    for (int i = 0; i < 3; i++) {
      if (!first) {
        task.log();
      }
      first = false;
    }
  }
}
"#,
    );
}

#[test]
fn condition_already_decided() {
    example(
        "condition-already-decided",
        r#"
class Limits {
  void check(int count, int limit, Object o) {
    if (count > limit) {
      warn();
      if (limit < count) { // want "`limit < count` is always true here, as an earlier test decided"
        warn();
      }
    }
    if (o == null) {
      return;
    }
    if (o != null) { // want "`o != null` is always true here, as an earlier test decided"
      warn();
    }
  }

  void fin(boolean run, int added, int needed) {
    try {
      if (run) {
        warn();
      }
    } catch (Throwable t) {
      warn();
    } finally {
      if (run) {
        warn();
      }
    }
    try {
      while (added < needed) {
        warn();
        added += 1;
      }
    } finally {
      if (added < needed) {
        warn();
      }
    }
  }

  void changed(int count, int limit) {
    if (count > limit) {
      count = 0;
      if (count > limit) {
        warn();
      }
    }
  }

  void warn() {}
}
"#,
    );
}

#[test]
fn null_check_after_dereference() {
    example(
        "null-check-after-dereference",
        r#"
class Users {
  String name(User user) {
    String name = user.getName();
    if (user == null) { // want "`user == null` comes after the value was already dereferenced"
      return "anonymous";
    }
    return name;
  }

  String checked(User user) {
    if (user == null) {
      return "anonymous";
    }
    return user.getName();
  }

  String branch(User user, boolean known) {
    if (known) {
      user.touch();
    }
    if (user != null) {
      return user.getName();
    }
    return "";
  }
}
"#,
    );
}

#[test]
fn nullable_dereference() {
    example(
        "nullable-dereference",
        r#"
class Sessions {
  void send(boolean pooled, Pool pool, String message) {
    Session session = null;
    if (pooled) {
      session = pool.take();
    }
    session.send(message); // want "`session` can be null here, so dereferencing it may throw"
  }

  void guarded(boolean pooled, Pool pool, String message) {
    Session session = null;
    if (pooled) {
      session = pool.take();
    }
    if (pooled) {
      session.send(message);
    }
  }

  void checked(Pool pool, String message) {
    Session session = pool.find();
    if (session == null) {
      log(message);
    }
    session.send(message); // want "`session` can be null here"
  }

  void log(String s) {}
}
"#,
    );
}

#[test]
fn dereference_of_null_on_every_path() {
    example(
        "dereference-of-null",
        r#"
class Panels {
  static void repaint(Component c) {
    Pane root = null;
    for (; c != null; c = c.getParent()) {
      if (c instanceof Pane) {
        root = (Pane) c;
      }
    }
    if (root != null) {
      root.repaint();
    } else {
      c.repaint(); // want "`c` is null on every path to here, so dereferencing it throws"
    }
  }

  void sample() {
    Connection c = null;
    c.close();
  }
}
"#,
    );
}

#[test]
fn lock_held_on_return() {
    example(
        "lock-held-on-return",
        r#"
import java.util.concurrent.locks.ReentrantLock;

class Queue {
  private final ReentrantLock lock = new ReentrantLock();
  private final java.util.ArrayDeque<String> items = new java.util.ArrayDeque<>();

  String take() {
    lock.lock(); // want "`lock` is still held on a path that returns"
    if (items.isEmpty()) {
      return null;
    }
    String item = items.poll();
    lock.unlock();
    return item;
  }

  String safe() {
    lock.lock();
    try {
      return items.poll();
    } finally {
      lock.unlock();
    }
  }

  boolean attempt() {
    if (!lock.tryLock()) {
      return false;
    }
    items.clear();
    lock.unlock();
    return true;
  }

  void acquire() {
    lock.lock();
  }
}
"#,
    );
}

#[test]
fn resource_open_on_return() {
    example(
        "resource-open-on-return",
        r#"
import java.io.BufferedReader;
import java.io.FileReader;
import java.io.IOException;
import java.util.List;

class Headers {
  List<String> read(String path) throws IOException {
    BufferedReader reader = new BufferedReader(new FileReader(path)); // want "this resource is closed on some paths but still open on a path that returns"
    String header = reader.readLine();
    if (header == null) {
      return List.of();
    }
    reader.close();
    return List.of(header);
  }

  List<String> managed(String path) throws IOException {
    try (BufferedReader reader = new BufferedReader(new FileReader(path))) {
      return List.of(reader.readLine());
    }
  }

  BufferedReader handed(String path, boolean keep) throws IOException {
    BufferedReader reader = new BufferedReader(new FileReader(path));
    if (keep) {
      return reader;
    }
    reader.close();
    return null;
  }

  void nulls(String path) throws IOException {
    FileReader in = null;
    try {
      in = new FileReader(path);
      in.read();
    } finally {
      if (in != null) {
        in.close();
      }
    }
  }
}
"#,
    );
}
