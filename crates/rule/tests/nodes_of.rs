//! `Context::nodes_of` gives exactly the nodes a scan of the whole tree would find, in the
//! same order, for every kind.

use std::sync::atomic::{AtomicUsize, Ordering};

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::testing::run;
use tx0_rule::{Context, LanguagePack, Rule};
use tx0_syntax::SyntaxKind;

struct CompareWithScan {
    info: RuleInfo,
    checked: AtomicUsize,
}

impl Rule for CompareWithScan {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let kinds = tree.nodes().iter().map(|n| n.kind.raw()).max().unwrap_or(0);
        // One kind past the largest present, which has no nodes.
        for raw in 0..=kinds + 1 {
            let kind = SyntaxKind::new(raw);
            let scanned: Vec<_> = tree.root().descendants().filter(|n| n.kind() == kind).collect();
            let indexed: Vec<_> = cx.nodes_of(kind).collect();
            assert_eq!(indexed, scanned, "kind {raw}");
            assert_eq!(cx.nodes_of(kind).len(), scanned.len());
            self.checked.fetch_add(scanned.len(), Ordering::Relaxed);
        }
    }
}

fn pack() -> LanguagePack {
    LanguagePack {
        language: &tx0_go::GO,
        extensions: &["go"],
        parse: tx0_go::parse,
        symbol: |_| String::new(),
        symbol_path: None,
        comments: tx0_rule::CommentSyntax { line: &[], block: &[], jsx: false },
        skips: |_| false,
        tests: |_| false,
        generated: |_| false,
        imports: None,
        rules: Vec::new().into(),
        summarize: None,
        recognizes: None,
        templated: None,
    }
}

fn compare(text: &str) -> usize {
    let rule = CompareWithScan {
        info: RuleInfo {
            id: "test/x:compare".into(),
            tier: Tier::Default,
            level: Level::Warning,
            tags: Vec::new(),
            params: Vec::new(),
            summary: "compare".into(),
            version: 1,
            depth: tx0_config::Depth::Fast,
        },
        checked: AtomicUsize::new(0),
    };
    let _ = run(&pack(), &rule, text);
    rule.checked.into_inner()
}

#[test]
fn every_kind_matches_a_full_scan() {
    let program = "package p\n\nfunc f(x int) int {\n\tif x > 0 { return x }\n\tfor i := 0; i < x; i++ { x += i }\n\treturn -x\n}\n";
    assert!(compare(program) > 20);
    assert!(compare(&program.repeat(50)) > 1000);
}

#[test]
fn damaged_and_empty_files_match_too() {
    assert_eq!(compare(""), 1);
    compare("package p\nfunc (\n\tx := [}\n");
    // Bytes that are not Go at all, from a fixed sequence.
    let mut state = 0x2545_f491_u32;
    let noise: String = (0..4000)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let alphabet = b" \n{}()[];=+-*/<>!&|.,:\"'`abcxyz019func if for return package";
            char::from(alphabet[state as usize % alphabet.len()])
        })
        .collect();
    compare(&noise);
}
