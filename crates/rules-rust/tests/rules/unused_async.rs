use crate::common::example;

#[test]
fn unused_async() {
    example(
        "unused-async",
        r#"
async fn add(a: u8, b: u8) -> u8 { // want "`add` is `async` but never awaits"
    a + b
}

async fn fetch() -> u8 {
    get().await
}

trait Service {
    async fn call(&self) -> u8;
}

impl Service for Unit {
    async fn call(&self) -> u8 {
        1
    }
}
"#,
    );
}
