mod common;

use common::example;

#[test]
fn has_next_calls_next() {
    example(
        "has-next-calls-next",
        r#"
import java.util.Iterator;

class Lines implements Iterator<String> {
  private String pending;

  @Override
  public boolean hasNext() {
    return next() != null; // want "`hasNext()` calls `next()`"
  }

  @Override
  public String next() {
    return pending;
  }
}

class Wrapper implements Iterator<String> {
  private final Iterator<String> inner = null;
  private String peeked;

  @Override
  public boolean hasNext() {
    if (peeked == null && inner.hasNext()) {
      peeked = inner.next();
    }
    return peeked != null;
  }

  @Override
  public String next() {
    String p = peeked;
    peeked = null;
    return p;
  }
}
"#,
    );
}
