mod common;

use common::example;

#[test]
fn compare_subtraction() {
    example(
        "compare-subtraction",
        r#"
import java.util.Comparator;

class Item implements Comparable<Item> {
  int size;
  char grade;

  @Override
  public int compareTo(Item other) {
    if (grade != other.grade) {
      return grade - other.grade;
    }
    return size - other.size; // want "`size - other.size` can overflow and give the wrong sign"
  }

  static final Comparator<Item> BY_SIZE = new Comparator<Item>() {
    @Override
    public int compare(Item a, Item b) {
      return Integer.compare(a.size, b.size);
    }
  };
}
"#,
    );
}
