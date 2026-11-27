mod common;

use common::example;

#[test]
fn exposed_static_state() {
    example(
        "exposed-static-state",
        r#"
class Settings {
  public static int retries = 3; // want "this `public static` field can be reassigned by any code"
  public static final String[] HOSTS = {"a", "b"}; // want "the elements of this `public static final` array can be changed"
  public static final String[] NONE = new String[0];
  public static final int LIMIT = 10;
  private static int count;
}
"#,
    );
}
