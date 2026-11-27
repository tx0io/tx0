mod common;

use common::example;

#[test]
fn shared_iterator_state() {
    example(
        "shared-iterator-state",
        r#"
import java.util.Iterator;

class Range implements Iterable<Integer>, Iterator<Integer> {
  private int next;

  @Override
  public Iterator<Integer> iterator() {
    return this; // want "`iterator()` returns the object itself"
  }

  @Override
  public boolean hasNext() {
    return next < 10;
  }

  @Override
  public Integer next() {
    return next++;
  }
}
"#,
    );
}
