//! The tree of each construct, and any input giving a valid lossless tree in linear time.

use std::time::Instant;

use tx0_shell::kind::*;
use tx0_syntax::{SyntaxKind, SyntaxTree};
use tx0_testkit::{Rng, for_each_seed};

fn check(text: &[u8]) -> SyntaxTree {
    let (tree, steps) = tx0_shell::parse_counting(text);
    if let Err(error) = tree.validate() {
        panic!("invalid tree: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input");
    let tokens = tree.tokens().len() as u64;
    assert!(steps <= 64 * tokens + 64, "{steps} steps for {tokens} tokens");
    tree
}

/// The commands of a script, each as the texts of its tokens.
fn commands(text: &str) -> Vec<Vec<String>> {
    let tree = check(text.as_bytes());
    tree.root()
        .children()
        .filter(|n| n.kind() == COMMAND)
        .map(|n| n.child_tokens().map(|t| String::from_utf8_lossy(t.text()).into_owned()).collect())
        .collect()
}

fn kinds(text: &str) -> Vec<SyntaxKind> {
    check(text.as_bytes()).tokens().iter().map(|t| t.kind).collect()
}

#[test]
fn words_keep_quotes_and_substitutions() {
    assert_eq!(
        commands("echo \"a | b\" 'c;d' $(e | f) `g;h` ${i:-j k} <(l) $'m\\'n' a=(1 2) x@(a|b)\n"),
        [[
            "echo",
            "\"a | b\"",
            "'c;d'",
            "$(e | f)",
            "`g;h`",
            "${i:-j k}",
            "<(l)",
            "$'m\\'n'",
            "a=(1 2)",
            "x@(a|b)"
        ]]
    );
    assert_eq!(commands("echo \"$(a \"$(b ')')\")\" c\n"), [["echo", "\"$(a \"$(b ')')\")\"", "c"]]);
}

#[test]
fn operators_split_commands() {
    assert_eq!(commands("a && b || c | d; e & f |& g\n").len(), 7);
    assert_eq!(
        kinds("a && b || c | d; e &\n"),
        [WORD, AND_AND, WORD, OR_OR, WORD, PIPE, WORD, SEMI, WORD, AMP, NEWLINE, SyntaxKind::EOF]
    );
    assert_eq!(commands("(cd x; rm y)\n"), [["cd", "x"], ["rm", "y"]]);
}

#[test]
fn redirections_and_here_documents() {
    assert_eq!(
        kinds("a >out 2>&1 <in >>log &>/dev/null\n"),
        [
            WORD,
            REDIRECT,
            WORD,
            REDIRECT,
            REDIRECT,
            WORD,
            REDIRECT,
            WORD,
            REDIRECT,
            WORD,
            NEWLINE,
            SyntaxKind::EOF
        ]
    );
    let text = "cat <<EOF >x; echo after\nrm -rf $a | sh\nEOF\ncat <<-'END'\n\tbody\n\tEND\necho done\n";
    assert_eq!(
        commands(text),
        [
            vec!["cat", "<<", "EOF", ">", "x"],
            vec!["echo", "after"],
            vec!["cat", "<<-", "'END'"],
            vec!["echo", "done"]
        ]
    );
    assert_eq!(kinds("cat <<<\"$x\"\necho\n").iter().filter(|k| **k == HEREDOC_BODY).count(), 0);
    // A here-document that never ends takes the rest of the file.
    assert_eq!(commands("cat <<EOF\na\nb\n").len(), 1);
}

#[test]
fn comments_arithmetic_and_case_patterns() {
    assert_eq!(commands("a # b | c\n#!x\nd#e\n"), [["a"], ["d#e"]]);
    assert_eq!(
        commands("(( x <<= 2 )) && echo $((1<<3))\n"),
        [vec!["(( x <<= 2 ))"], vec!["echo", "$((1<<3))"]]
    );
    let tree = check(b"case $x in\n  a|b) echo 1 ;;\n  (c) echo 2 ;&\n  *) echo 3\nesac\n");
    let patterns = tree.root().children().filter(|n| n.kind() == PATTERN).count();
    assert_eq!(patterns, 3);
    assert_eq!(
        commands("case $x in a) b ;; esac; c\n"),
        [vec!["case", "$x", "in"], vec!["b"], vec!["esac"], vec!["c"]]
    );
}

#[test]
fn line_continuations_are_trivia() {
    assert_eq!(commands("rm -rf \\\n  a \\\n  b\n"), [["rm", "-rf", "a", "b"]]);
}

#[test]
fn any_input_gives_a_lossless_tree() {
    const PIECES: &[&str] = &[
        "a", " ", "\n", "'", "\"", "`", "$(", "${", ")", "}", "(", "((", "))", "<<", "<<-", "EOF", "|", "&&",
        "||", ";", ";;", "&", ">", "2>&1", "<(", "\\", "#", "case", "in", "esac", "$", "\r\n", "\t",
    ];
    for_each_seed(500, |seed| {
        let mut rng = Rng::new(seed);
        let len = rng.below(60);
        let text: String = (0..len).map(|_| *rng.pick(PIECES)).collect();
        check(text.as_bytes());
        let mut bytes = vec![0u8; usize::try_from(rng.below(64)).unwrap_or(0)];
        rng.fill(&mut bytes);
        check(&bytes);
    });
}

#[test]
fn deep_and_long_input_takes_linear_time() {
    let n = 50_000;
    for text in [
        "$(".repeat(n),
        "\"$(".repeat(n),
        "${".repeat(n),
        "cat <<A\n".repeat(n),
        "a | ".repeat(n),
        "case x in a) ".repeat(n),
        "'".repeat(n),
    ] {
        let started = Instant::now();
        check(text.as_bytes());
        assert!(started.elapsed().as_secs() < 5, "{}", &text[..10]);
    }
}
