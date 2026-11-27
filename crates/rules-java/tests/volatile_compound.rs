mod common;

use common::example;

#[test]
fn volatile_compound() {
    example(
        "volatile-compound",
        r#"
class Stats {
  private volatile int hits;
  private volatile long bytes;
  private int plain;

  void record(int size) {
    hits++; // want "this update of the `volatile` field `hits` is not atomic"
    this.bytes += size; // want "the `volatile` field `bytes`"
    plain++;
    hits = 0;
    synchronized (this) {
      hits++;
    }
  }
}
"#,
    );
}
