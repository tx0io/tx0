mod common;

use common::example;

#[test]
fn archive_entry_path() {
    example(
        "archive-entry-path",
        r#"package p

import (
	"archive/tar"
	"io"
	"os"
	"path/filepath"
)

func extract(r io.Reader, dest string) error {
	tr := tar.NewReader(r)
	for {
		hdr, err := tr.Next()
		if err != nil {
			return err
		}
		target := filepath.Join(dest, hdr.Name) // want "`hdr.Name` comes from the archive and may lead outside the directory"
		if err := os.WriteFile(target, nil, 0o600); err != nil {
			return err
		}
	}
}

func checked(r io.Reader, dest string) error {
	tr := tar.NewReader(r)
	hdr, err := tr.Next()
	if err != nil {
		return err
	}
	if !filepath.IsLocal(hdr.Name) {
		return nil
	}
	return os.WriteFile(filepath.Join(dest, hdr.Name), nil, 0o600)
}
"#,
    );
}
