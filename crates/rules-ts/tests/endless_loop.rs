mod common;

use common::example;

#[test]
fn endless_loop() {
    example(
        "endless-loop",
        r#"
export function spin(poll: () => boolean) {
  while (true) { // want "this loop never ends: nothing leaves it"
    poll();
  }
}
export function wait(poll: () => boolean) {
  while (true) {
    if (poll()) {
      break;
    }
  }
  for (;;) {
    if (poll()) {
      return;
    }
  }
}
export async function tick(poll: () => Promise<void>) {
  while (true) {
    await poll();
  }
}
"#,
    );
}
