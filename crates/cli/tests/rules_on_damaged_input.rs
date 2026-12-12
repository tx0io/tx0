//! Every rule of every pack on damaged and random input: a rule must not panic on any text,
//! however broken, since an editor shows it every half-typed state of a file. The checker
//! catches a panic and reports it as a failure of the rule, which is what this test looks
//! for. Inputs are the snapshot files of each parser with random edits, and random text.

use std::fs;
use std::path::Path;

use tx0_config::{Effective, Level};
use tx0_rule::{INTERNAL_RULE, LanguagePack, Rule, analyze};
use tx0_testkit::{Rng, for_each_seed};

/// Pieces of text that matter to the parsers and the rules, so that edits hit interesting
/// cases rather than only breaking identifiers.
const PIECES: &[&str] = &[
    "(", ")", "{", "}", "[", "]", ";", ",", ".", ":", "=", "==", "!", "&&", "||", "+", "-", "*", "/", "<",
    ">", "\"", "'", "`", "\n", " ", "\t", "\\", "#", "//", "/*", "*/", "0", "x", "_", "if ", "for ",
    "return ", "def ", "class ", "func ", "import ", "null", "None", "nil", "é", "\u{202e}", "\0",
];

fn effective(rule: &dyn Rule) -> Effective {
    let info = rule.info();
    Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    }
}

/// The snapshot files of a parser crate, by path.
fn snapshots(crate_dir: &str) -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(crate_dir).join("tests/snapshots");
    let mut out: Vec<(String, String)> = fs::read_dir(&dir)
        .expect("the snapshot directory exists")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e != "tree"))
        .filter_map(|p| Some((p.file_name()?.to_str()?.to_owned(), fs::read_to_string(&p).ok()?)))
        .collect();
    out.sort();
    out
}

fn mutate(rng: &mut Rng, text: &str) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for _ in 0..=rng.below(6) {
        let at = rng.index(chars.len() + 1);
        match rng.below(5) {
            0 => {
                let piece: Vec<char> = rng.pick(PIECES).chars().collect();
                chars.splice(at..at, piece);
            }
            1 => {
                let end = (at + rng.index(24)).min(chars.len());
                chars.drain(at..end);
            }
            2 => {
                let end = (at + rng.index(64)).min(chars.len());
                let copy = chars[at..end].to_vec();
                let to = rng.index(chars.len() + 1);
                chars.splice(to..to, copy);
            }
            3 => chars.truncate(at),
            _ if at < chars.len() => chars[at] = rng.pick(PIECES).chars().next().unwrap_or(' '),
            _ => {}
        }
    }
    chars.into_iter().collect()
}

fn random_text(rng: &mut Rng) -> String {
    (0..rng.index(64)).map(|_| *rng.pick(PIECES)).collect()
}

/// Runs every rule of the packs on edited snapshots and random text, and fails on the
/// first text on which a rule panics.
fn survives(packs: &[LanguagePack], crate_dir: &str) {
    let seeds = snapshots(crate_dir);
    assert!(!seeds.is_empty(), "{crate_dir} has snapshots");
    let effective: Vec<Vec<Effective>> =
        packs.iter().map(|p| p.rules.iter().map(|r| effective(r.as_ref())).collect()).collect();
    for_each_seed(48, |seed| {
        let mut rng = Rng::new(seed);
        let (path, text) = rng.pick(&seeds);
        // A pack without extensions reads every file no other pack reads.
        let handles = |p: &LanguagePack| p.handles(path) || p.extensions.is_empty();
        let Some(index) = packs.iter().position(handles) else { return };
        let pack = &packs[index];
        let rules: Vec<(&dyn Rule, &Effective)> =
            pack.rules.iter().map(AsRef::as_ref).zip(effective[index].iter()).collect();
        let text = if rng.chance(1, 8) { random_text(&mut rng) } else { mutate(&mut rng, text) };
        let analysis = analyze(pack, &rules, path, &text);
        let failures: Vec<&str> = analysis
            .findings
            .iter()
            .filter(|f| f.rule == INTERNAL_RULE)
            .map(|f| f.message.as_str())
            .collect();
        assert!(failures.is_empty(), "{path}, seed {seed}: {failures:?}\n---\n{text}\n---");
    });
}

#[test]
fn c_rules_survive_damaged_input() {
    survives(&[tx0_c_rules::pack()], "lang-c");
}

#[test]
fn go_rules_survive_damaged_input() {
    survives(&[tx0_go_rules::pack()], "lang-go");
}

#[test]
fn java_rules_survive_damaged_input() {
    survives(&[tx0_java_rules::pack()], "lang-java");
}

#[test]
fn python_rules_survive_damaged_input() {
    survives(&[tx0_python_rules::pack()], "lang-python");
}

#[test]
fn javascript_and_typescript_rules_survive_damaged_input() {
    survives(&tx0_ts_rules::packs(), "lang-ts");
}

#[test]
fn kotlin_rules_survive_damaged_input() {
    survives(&[tx0_kotlin_rules::pack()], "lang-kotlin");
}

#[test]
fn rust_rules_survive_damaged_input() {
    survives(&[tx0_rust_rules::pack()], "lang-rust");
}

#[test]
fn php_rules_survive_damaged_input() {
    survives(&[tx0_php_rules::pack()], "lang-php");
}

#[test]
fn csharp_rules_survive_damaged_input() {
    survives(&[tx0_csharp_rules::pack()], "lang-csharp");
}

#[test]
fn cpp_rules_survive_damaged_input() {
    survives(&[tx0_cpp_rules::pack()], "lang-cpp");
}

#[test]
fn sql_rules_survive_damaged_input() {
    survives(&tx0_sql_rules::packs(), "lang-sql");
}

#[test]
fn shell_rules_survive_damaged_input() {
    survives(&[tx0_shell_rules::pack()], "lang-shell");
}

#[test]
fn secret_rules_survive_damaged_input() {
    survives(&[tx0_secrets_rules::pack_with(tx0_secrets_rules::rules())], "lang-python");
}
