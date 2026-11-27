mod common;

use common::example;

#[test]
fn unused_stream() {
    example(
        "unused-stream",
        r#"
import java.util.List;
import java.util.stream.IntStream;

class Report {
  void print(List<String> names) {
    names.stream().filter(n -> n.isEmpty()).map(String::trim); // want "the stream ends in `map`, so nothing runs"
    names.stream().peek(System.out::println); // want "the stream ends in `peek`"
    IntStream.range(0, 3).map(i -> i * 2); // want "the stream ends in `map`"
    names.stream().filter(n -> n.isEmpty()).forEach(System.out::println);
    names.forEach(System.out::println);
  }
}
"#,
    );
}
