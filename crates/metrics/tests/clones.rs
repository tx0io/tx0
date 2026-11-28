use tx0_metrics::clones::{
    Options, candidates, decode_fingerprints, duplicated_lines, encode_fingerprints, extend, fingerprints,
    places_by_file,
};
use tx0_metrics::{SEPARATOR, TokenStream};
use tx0_testkit::check;

/// A stream with one token per line.
fn stream(hashes: Vec<u32>) -> TokenStream {
    let lines = (1..=u32::try_from(hashes.len()).unwrap()).collect();
    TokenStream { hashes, lines }
}

fn search(streams: &[TokenStream], options: Options) -> Vec<tx0_metrics::clones::Clone> {
    let prints: Vec<Vec<(u64, u32)>> =
        streams.iter().map(|s| fingerprints(&s.hashes, options.min_tokens)).collect();
    let refs: Vec<&[(u64, u32)]> = prints.iter().map(Vec::as_slice).collect();
    let loaded: Vec<Option<TokenStream>> = streams.iter().cloned().map(Some).collect();
    extend(&candidates(&refs), &loaded, options)
}

#[test]
fn every_shared_run_of_the_minimum_length_is_found_whole() {
    check("shared runs", 300, |g| {
        let min_tokens = g.int_in(10u32..=60);
        let options = Options { min_tokens, min_lines: 1 };
        // Tokens from a large alphabet, so that unrelated code rarely repeats by chance.
        let token = |g: &mut tx0_testkit::Gen| g.int_in(2u32..=1_000_000);
        let shared: Vec<u32> = (0..g.int_in(min_tokens..=min_tokens * 2)).map(|_| token(g)).collect();
        let before_a: Vec<u32> = (0..g.int_in(0u32..=80)).map(|_| token(g)).collect();
        let after_a: Vec<u32> = (0..g.int_in(0u32..=80)).map(|_| token(g)).collect();
        let before_b: Vec<u32> = (0..g.int_in(0u32..=80)).map(|_| token(g)).collect();
        let a = stream([before_a.clone(), shared.clone(), after_a].concat());
        let b = stream([before_b.clone(), shared.clone(), vec![1]].concat());
        let clones = search(&[a, b], options);
        let found = clones.iter().any(|c| {
            c.original.file == 0
                && c.copy.file == 1
                && c.original.start as usize <= before_a.len()
                && c.original.end as usize >= before_a.len() + shared.len()
                && c.copy.start as usize <= before_b.len()
        });
        assert!(found, "{clones:?}");
        for c in &clones {
            assert!(c.tokens() >= min_tokens);
        }
    });
}

#[test]
fn short_runs_separators_and_lines_limit_what_counts() {
    let run: Vec<u32> = (100..130).collect();
    let a = stream([vec![2, 3], run.clone(), vec![4]].concat());
    let b = stream([vec![5], run.clone()].concat());
    assert_eq!(search(&[a.clone(), b.clone()], Options { min_tokens: 31, min_lines: 1 }), []);
    let clones = search(&[a.clone(), b.clone()], Options { min_tokens: 30, min_lines: 1 });
    assert_eq!(clones.len(), 1);
    assert_eq!((clones[0].original.start, clones[0].original.end), (2, 32));
    assert_eq!((clones[0].copy.first_line, clones[0].copy.last_line), (2, 31));
    assert_eq!(search(&[a.clone(), b.clone()], Options { min_tokens: 30, min_lines: 31 }), []);
    // A separator in the middle splits the run.
    let mut split = run.clone();
    split[15] = SEPARATOR;
    let c = stream(split);
    assert_eq!(search(&[a.clone(), c], Options { min_tokens: 20, min_lines: 1 }), []);
    // Separators never match each other.
    let seps = stream(vec![SEPARATOR; 40]);
    assert_eq!(search(&[seps.clone(), seps], Options { min_tokens: 10, min_lines: 1 }), []);
}

#[test]
fn a_file_repeating_itself_gives_copies_that_do_not_overlap() {
    let run: Vec<u32> = (100..140).collect();
    let a = stream([run.clone(), vec![7], run.clone(), vec![8], run.clone()].concat());
    let clones = search(std::slice::from_ref(&a), Options { min_tokens: 20, min_lines: 1 });
    assert!(!clones.is_empty());
    for c in &clones {
        assert_eq!((c.original.file, c.copy.file), (0, 0));
        assert!(c.original.end <= c.copy.start, "{c:?}");
    }
    let lines = duplicated_lines(&places_by_file(&clones, 1)[0], &a);
    assert_eq!(lines.len(), 120, "every token of the three runs, not the two between");
    // A run of one repeated token is not a clone of itself shifted by one.
    let same = stream(vec![9; 50]);
    for c in search(&[same], Options { min_tokens: 10, min_lines: 1 }) {
        assert!(c.original.end <= c.copy.start, "{c:?}");
    }
}

#[test]
fn equal_runs_have_equal_hashes_and_fingerprints_survive_encoding() {
    let run: Vec<u32> = (100..150).collect();
    let a = stream(run.clone());
    let b = stream([vec![3], run.clone()].concat());
    let c = stream([vec![4, 4], run.clone()].concat());
    let clones = search(&[a, b, c], Options { min_tokens: 20, min_lines: 1 });
    assert_eq!(clones.len(), 2, "{clones:?}");
    assert_eq!(clones[0].hash, clones[1].hash);
    assert_eq!(clones.iter().map(|c| (c.original.file, c.copy.file)).collect::<Vec<_>>(), [(0, 1), (1, 2)]);
    let prints = fingerprints(&run, 20);
    assert!(!prints.is_empty());
    assert_eq!(decode_fingerprints(&encode_fingerprints(&prints)).unwrap(), prints);
    assert_eq!(decode_fingerprints(&encode_fingerprints(&prints)[1..]), None);
    assert_eq!(fingerprints(&run[..5], 20), []);
}
