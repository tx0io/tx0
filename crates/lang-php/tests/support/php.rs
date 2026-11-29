//! PHP as the reference: whether its parser accepts a source.
//!
//! The PHP binary comes from `TX0_PHP`, or `php` on the path. It is asked once per batch,
//! with a file that lists the sources, and parses each with the tokenizer's parsing mode,
//! which runs PHP's parser and nothing after it: no compilation and no code of the file.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Parses each listed file and prints one verdict per line.
const ORACLE: &str = r#"
if (PHP_VERSION_ID < 80300) { exit(3); }
if (!function_exists('token_get_all')) { exit(4); }
foreach (file($argv[1], FILE_IGNORE_NEW_LINES) as $path) {
    $source = file_get_contents($path);
    try {
        token_get_all($source, TOKEN_PARSE);
        echo "accept\n";
    } catch (ParseError $error) {
        echo "reject\t", str_replace("\n", " ", $error->getMessage()), " on line ", $error->getLine(), "\n";
    } catch (Throwable $error) {
        echo "skip\t", get_class($error), "\n";
    }
}
"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Accept,
    Reject(String),
    Skip(String),
}

fn php() -> String {
    std::env::var("TX0_PHP").unwrap_or_else(|_| "php".to_owned())
}

/// PHP's verdicts on the files, in order, or `None` if no PHP of version 8.3 or later can
/// be run.
pub(crate) fn verdicts(paths: &[PathBuf], scratch: &Path) -> Option<Vec<Verdict>> {
    let list = scratch.join("sources.txt");
    let names: Vec<String> = paths.iter().map(|path| path.to_string_lossy().into_owned()).collect();
    fs::write(&list, names.join("\n")).expect("write the list of sources");
    // Without a php.ini (-n), a tokenizer built as a shared extension, as in the packages of
    // Debian and Ubuntu, is not loaded; it is then loaded by name.
    let output = [&["-n"][..], &["-n", "-d", "extension=tokenizer"][..]]
        .iter()
        .filter_map(|flags| Command::new(php()).args(*flags).arg("-r").arg(ORACLE).arg(&list).output().ok())
        .find(|output| output.status.success())?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let verdicts: Vec<Verdict> = text
        .lines()
        .map(|line| match line.split_once('\t') {
            Some(("reject", message)) => Verdict::Reject(message.to_owned()),
            Some((_, reason)) => Verdict::Skip(reason.to_owned()),
            None => Verdict::Accept,
        })
        .collect();
    assert_eq!(verdicts.len(), paths.len(), "one verdict per source");
    Some(verdicts)
}

/// PHP's verdicts on sources given as bytes, written to `scratch` first.
pub(crate) fn verdicts_on(sources: &[Vec<u8>], scratch: &Path) -> Option<Vec<Verdict>> {
    let paths: Vec<PathBuf> = sources
        .iter()
        .enumerate()
        .map(|(i, source)| {
            let path = scratch.join(format!("{i}.php"));
            fs::write(&path, source).expect("write a source");
            path
        })
        .collect();
    verdicts(&paths, scratch)
}
