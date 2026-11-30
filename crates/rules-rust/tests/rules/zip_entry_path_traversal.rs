use crate::common::example;

#[test]
fn zip_entry_path_traversal() {
    example(
        "zip-entry-path-traversal",
        r#"
use std::fs::File;
use std::path::Path;
use zip::ZipArchive;

fn extract(archive: &mut ZipArchive<File>, dir: &Path) -> std::io::Result<()> {
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let target = dir.join(entry.name()); // want "the entry's `name()` comes from the archive"
        let mut out = File::create(entry.name())?; // want "the entry's `name()` comes from the archive"
        std::io::copy(&mut entry, &mut out)?;
    }
    Ok(())
}

fn safe(archive: &mut ZipArchive<File>, dir: &Path) -> std::io::Result<()> {
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let Some(name) = entry.enclosed_name() else { continue };
        let target = dir.join(name);
        println!("{}", entry.name());
    }
    Ok(())
}

fn release(asset: &Asset, dir: &Path) -> std::path::PathBuf {
    dir.join(asset.name())
}

fn tar_entries(archive: &mut tar::Archive<File>, dir: &Path) -> std::io::Result<()> {
    for entry in archive.entries()? {
        let mut entry = entry?;
        let target = dir.join(entry.path()?); // want "the entry's `path()` comes from the archive"
        entry.unpack_in(dir)?;
    }
    Ok(())
}
"#,
    );
}
