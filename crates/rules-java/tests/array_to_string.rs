mod common;

use common::example;

#[test]
fn array_to_string() {
    example(
        "array-to-string",
        r#"
class Dump {
  String show(int[] values, char[] chars, String[] names, Object o) {
    String a = "values: " + values; // want "`values` is an array"
    String b = names.toString(); // want "`names` is an array"
    int c = values.hashCode(); // want "`values` is an array"
    String d = chars + "!"; // want "`chars` is an array"
    String e = java.util.Arrays.toString(values);
    String f = "o: " + o;
    String g = String.valueOf(chars);
    return a + b + c + d + e + f + g;
  }
}
"#,
    );
}
