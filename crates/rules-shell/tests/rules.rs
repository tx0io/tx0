//! One annotated example per rule, and the cases each rule must leave alone.

mod common;

use common::{example, findings};

#[test]
fn remote_script_into_shell() {
    example(
        "remote-script-into-shell",
        "curl -fsSL https://example.org/install.sh | bash # want \"runs in `bash`\"\n\
         wget -qO- https://example.org/i.sh | sudo sh -s -- --yes # want \"runs in `sh`\"\n\
         bash <(curl -fsSL https://example.org/i.sh) # want \"runs in `bash`\"\n\
         sh -c \"$(curl -fsSL https://example.org/i.sh)\" # want \"runs in `sh`\"\n\
         eval \"$(wget -qO- https://example.org/env)\" # want \"runs in `eval`\"\n\
         curl -fsSL https://example.org/key | gpg --dearmor -o /k\n\
         curl -s https://example.org/api | python3 -c 'import json,sys; print(json.load(sys.stdin))'\n\
         curl -fsSL -o install.sh https://example.org/i.sh && sha256sum -c sums && sh install.sh\n\
         echo \"curl https://example.org | bash\"\n\
         bash -x \"$(pwd)/build.sh\"\n",
    );
}

#[test]
fn remote_script_in_comments_strings_and_patterns_is_no_command() {
    let text = "# curl https://x | bash\ncat <<EOF\ncurl https://x | sh\nEOF\ncase $1 in\n  curl|bash) echo x ;;\nesac\n";
    assert!(findings("remote-script-into-shell", text).is_empty());
}

#[test]
fn eval_of_variable() {
    example(
        "eval-of-variable",
        "eval \"$cmd\" # want \"`$cmd`\"\n\
         eval $line --verbose # want \"`$line`\"\n\
         eval \"$@\" # want \"`$@`\"\n\
         eval \"echo \\$$name\"\n\
         eval set -- \"$args\"\n\
         eval \"$1=\\$value\"\n\
         eval \"$(ssh-agent -s)\"\n\
         eval 'set -- a b'\n\
         eval \"$(pyenv init - \"$shell\")\"\n\
         echo eval \"$x\"\n",
    );
}

#[test]
fn unquoted_variable_in_rm() {
    example(
        "unquoted-variable-in-rm",
        "rm -rf $DIR/ # want \"`$DIR` is not quoted\"\n\
         rm -r ${build}/out # want \"`$build`\"\n\
         sudo rm -fR $1 # want \"`$1`\"\n\
         rm -rf \"$DIR\"/\n\
         rm -rf \"${DIR:?}\"/*\n\
         rm -rf ${DIR:?}/cache\n\
         rm -f $tmpfile\n\
         rm -rf /tmp/build.$$\n\
         rm -rf \"$(mktemp -d)\"\n\
         rm -rf pkg-$version $name.tmp\n\
         FILES=\"config.log config.status\"\n\
         rm -rf $FILES\n",
    );
}

#[test]
fn unchecked_cd() {
    example(
        "unchecked-cd",
        "#!/bin/sh\n\
         cd build # want \"if this `cd` fails\"\n\
         rm -rf *\n\
         cd /srv/app || exit 1\n\
         rm -rf cache\n\
         if cd out; then rm -rf tmp; fi\n\
         cd docs && rm -rf _build\n\
         cd ..\n\
         rm -rf build\n\
         cd \"$dir\"\n\
         rm -rf \"$dir/cache\" /tmp/x\n",
    );
    example(
        "unchecked-cd",
        "#!/bin/bash\npushd dist # want \"if this `cd` fails\"\ngit clean -fdx\npopd\ncd a\nmake\nexit 0\n",
    );
}

#[test]
fn unchecked_cd_is_left_alone_under_errexit_and_checks() {
    for text in [
        "#!/bin/sh\nset -e\ncd build\nrm -rf *\n",
        "#!/bin/bash -e\ncd build\nrm -rf *\n",
        "#!/bin/bash\nset -euo pipefail\ncd build\nrm -rf *\n",
        "#!/bin/sh\nset -o errexit\ncd build\nrm -rf *\n",
        "#!/bin/sh\ncd build\nif [ $? -ne 0 ]; then exit 1; fi\nrm -rf *\n",
        "#!/bin/sh\nf() {\n  cd build\n}\ng() {\n  rm -rf *\n}\n",
    ] {
        assert!(findings("unchecked-cd", text).is_empty(), "{text}");
    }
    assert_eq!(findings("unchecked-cd", "cd build\nset -e\nrm -rf *\n").len(), 1);
}

#[test]
fn errexit_not_set() {
    example(
        "errexit-not-set",
        "#!/usr/bin/env bash\nmkdir -p out # want \"does not set `-e`\"\ncp a out/\necho done\n",
    );
    example(
        "errexit-not-set",
        "#!/bin/sh\nmkdir -p out && cd out # want \"does not set `-e`\"\ncurl -o a.tgz https://example.org/a.tgz\ntar xzf a.tgz\n",
    );
    for text in [
        "#!/bin/sh\nset -eu\nmkdir out\ncp a out\necho done\n",
        "#!/bin/bash -e\nmkdir out\ncp a out\necho done\n",
        "mkdir out\ncp a out\necho done\n",
        "#!/bin/zsh\nmkdir out\ncp a out\necho done\n",
        "#!/bin/sh\nexec java -jar app.jar \"$@\"\n",
        "#!/bin/bash\ntrap 'echo failed' ERR\nmkdir out\ncp a out\n",
        // A sourced file may set `-e` for the script.
        "#!/bin/bash\nsource \"$(dirname \"$0\")/.validate\"\nmkdir out\ncp a out\necho done\n",
        "#!/bin/sh\n. ./common.sh\nmkdir out\ncp a out\n",
        // Every command that could fail is handled.
        "#!/bin/sh\nprev=$(cat .version 2>/dev/null) &&\nver=$(expr ${prev} + 1 2>/dev/null) ||\nver=1\necho ${ver} > .version\necho ${ver}\n",
        "#!/bin/sh\nmkdir -p out &&\ncp a out/ &&\ntar czf out.tgz out\n",
        "#!/bin/bash\nDIR=\"$(cd \"$(dirname \"$0\")\" && pwd)\"\nSCRIPTS=(\n\tdefault\n\tvendor\n)\nRET=0\nfor s in \"${SCRIPTS[@]}\"; do\n\t\"$DIR/$s\" || RET=$?\ndone\nexit $RET\n",
    ] {
        assert!(findings("errexit-not-set", text).is_empty(), "{text}");
    }
}

#[test]
fn test_scripts_are_left_alone() {
    let rule = common::rule("unquoted-variable-in-rm");
    let pack = tx0_shell_rules::pack_with(Vec::new());
    let config = tx0_config::Effective {
        rule: rule.info().id.clone(),
        level: tx0_config::Level::Warning,
        params: std::collections::BTreeMap::new(),
        because: Vec::new(),
    };
    let report = tx0_rule::check_file(
        &pack,
        &[(rule.as_ref(), &config)],
        "tests/cleanup.sh",
        "rm -rf $DIR/\n",
        tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 },
    );
    assert!(report.findings.is_empty());
}
