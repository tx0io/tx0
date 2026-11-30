use crate::common::example;

#[test]
fn cors_any_origin() {
    example(
        "cors-any-origin",
        r#"
use tower_http::cors::{Any, CorsLayer};

fn layers() -> (CorsLayer, CorsLayer, CorsLayer) {
    let open = CorsLayer::permissive(); // want "`CorsLayer::permissive` lets every origin read"
    let any = CorsLayer::new().allow_origin(Any); // want "`allow_origin` lets every origin read"
    let listed = CorsLayer::new().allow_origin(["https://example.com".parse().unwrap()]);
    (open, any, listed)
}

fn actix() -> actix_cors::Cors {
    actix_cors::Cors::default().allow_any_origin() // want "`allow_any_origin` lets every origin read"
}

fn star(builder: Builder) -> Builder {
    builder.allow_origin("*") // want "`allow_origin` lets every origin read"
}

fn restricted() -> actix_cors::Cors {
    actix_cors::Cors::default().allowed_origin("https://example.com")
}
"#,
    );
}
