use crate::common::example;

#[test]
fn request_path_traversal() {
    example(
        "request-path-in-file-access",
        r#"
use axum::extract::{Path, Query};
use std::path::PathBuf;

async fn download(Path(name): Path<String>) -> Vec<u8> {
    let path = PathBuf::from("/srv/files").join(&name); // want "`name` comes from the request and is used as a path by `join`"
    std::fs::read(path).unwrap_or_default()
}

async fn report(Query(params): Query<ReportParams>) -> String {
    std::fs::read_to_string(format!("reports/{}.txt", params.file)).unwrap_or_default() // want "`params` comes from the request and is used as a path by `fs::read_to_string`"
}

async fn checked(Path(name): Path<String>) -> Vec<u8> {
    if name.contains("..") || name.contains('/') {
        return Vec::new();
    }
    std::fs::read(PathBuf::from("/srv/files").join(&name)).unwrap_or_default()
}

async fn canonical(Path(name): Path<String>) -> Vec<u8> {
    let root = PathBuf::from("/srv/files");
    let path = root.join(&name).canonicalize().unwrap();
    if !path.starts_with(&root) {
        return Vec::new();
    }
    std::fs::read(path).unwrap_or_default()
}

async fn captured(Path(file): Path<String>) -> Vec<u8> {
    std::fs::read(format!("/srv/exports/{file}")).unwrap_or_default() // want "`file` comes from the request and is used as a path by `fs::read`"
}

async fn numeric(Path(id): Path<u64>) -> Vec<u8> {
    std::fs::read(format!("data/{id}.json")).unwrap_or_default()
}

async fn by_uuid(Path(id): Path<uuid::Uuid>) -> Vec<u8> {
    std::fs::read(PathBuf::from("data").join(id.to_string())).unwrap_or_default()
}

fn local(name: &str) -> PathBuf {
    PathBuf::from("/srv").join(name)
}
"#,
    );
}

#[test]
fn actix_path() {
    example(
        "request-path-in-file-access",
        r#"
use actix_web::{get, web};

#[get("/files/{name}")]
async fn serve(path: web::Path<String>) -> std::io::Result<actix_files::NamedFile> {
    actix_files::NamedFile::open(path.into_inner()) // want "`path` comes from the request and is used as a path by `NamedFile::open`"
}
"#,
    );
}
