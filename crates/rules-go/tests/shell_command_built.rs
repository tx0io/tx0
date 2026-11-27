mod common;

use common::example;

#[test]
fn shell_command_built() {
    example(
        "shell-command-built",
        r#"package p

import (
	"context"
	"os/exec"
)

const listing = "ls -la"

func f(ctx context.Context, name string) error {
	if err := exec.Command("sh", "-c", "tar xf "+name).Run(); err != nil { // want "this command line is built at run time and run by `sh`"
		return err
	}
	if err := exec.CommandContext(ctx, "/bin/bash", "-c", name).Run(); err != nil { // want "this command line is built at run time and run by `bash`"
		return err
	}
	if err := exec.Command("sh", "-c", listing).Run(); err != nil {
		return err
	}
	return exec.Command("tar", "xf", name).Run()
}
"#,
    );
}
