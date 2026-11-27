mod common;

use common::example;

#[test]
fn zero_core_threads() {
    example(
        "zero-core-threads",
        r#"
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledThreadPoolExecutor;

class Timers {
  ScheduledExecutorService a = new ScheduledThreadPoolExecutor(0); // want "the scheduled pool has no core threads"
  ScheduledExecutorService b = Executors.newScheduledThreadPool(0); // want "the scheduled pool has no core threads"
  ScheduledExecutorService c = Executors.newScheduledThreadPool(1);
}
"#,
    );
}
