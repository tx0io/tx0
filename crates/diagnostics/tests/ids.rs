//! Finding ids: their format, stability, check symbol, prefixes and collisions.

use std::collections::BTreeSet;

use tx0_diagnostics::{
    ALPHABET, BODY_LENGTH, Finding, ID_LENGTH, IdError, MIN_PREFIX, PATH_SYMBOLS, Severity, Span,
    finding_ids, id_hash, id_key, identity, ids_of_hashes, is_well_formed, resolve_id, resolve_id_in,
    sort_findings,
};
use tx0_fingerprint::Fingerprint;
use tx0_testkit::{Gen, Rng, check, for_each_seed};

const RULES: [&str; 3] = ["tx0/go:self-assignment", "tx0/python:is-literal", "tx0/ts:no-debugger"];
const SYMBOLS: [&str; 4] = ["", "main", "server.Handler.ServeHTTP", "f"];
const SNIPPETS: [&str; 5] = ["x = x", "x is 1", "debugger", "if ok == true {\n\treturn\n}", "a + b"];
const PATHS: [&str; 5] = ["main.go", "lib/a.py", "src/app.ts", "cmd/tool/main.go", "b.py"];

/// A finding as a rule makes it, from what goes into its identity.
fn made(path: &str, rule: &str, symbol: &str, snippet: &str, occurrence: u32, start: u32) -> Finding {
    Finding {
        rule: rule.into(),
        severity: Severity::Warning,
        path: path.into(),
        span: Span::new(start, start + 1),
        message: "m".into(),
        labels: Vec::new(),
        notes: Vec::new(),
        fix: None,
        identity: identity(rule, symbol, snippet, occurrence),
    }
}

/// Findings with identities drawn from a few rules, symbols and snippets, so that the same
/// identity often turns up in several files.
fn findings(g: &mut Gen) -> Vec<Finding> {
    let mut findings = g.vec(0..=40, |g| {
        let occurrence = g.int_in(0..=2);
        let start = g.int_in(0..=1000);
        made(g.pick(&PATHS), g.pick(&RULES), g.pick(&SYMBOLS), g.pick(&SNIPPETS), occurrence, start)
    });
    // One identity per file, as rules count occurrences per file.
    let mut seen = BTreeSet::new();
    findings.retain(|f| seen.insert((f.path.clone(), f.identity)));
    sort_findings(&mut findings);
    findings
}

/// Whether the identity of `finding` occurs in only one file of `findings`.
fn alone(findings: &[Finding], finding: &Finding) -> bool {
    findings.iter().filter(|f| f.identity == finding.identity).count() == 1
}

#[test]
fn ids_are_crockford_base32_with_a_check_symbol() {
    check("ids_are_crockford_base32_with_a_check_symbol", 200, |g| {
        let findings = findings(g);
        let ids = finding_ids(&findings);
        let unique: BTreeSet<&String> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "ids are unique: {ids:?}");
        for id in &ids {
            assert!(id.len() >= ID_LENGTH, "{id}");
            assert!(id.bytes().all(|b| ALPHABET.contains(&b)), "{id}");
            assert!(is_well_formed(id), "{id}");
        }
    });
}

#[test]
fn the_same_findings_get_the_same_ids_on_every_run_and_thread() {
    let findings = vec![
        made("main.go", RULES[0], "main", "x = x", 0, 10),
        made("lib/a.py", RULES[1], "f", "x is 1", 0, 4),
        made("lib/b.py", RULES[1], "f", "x is 1", 0, 4),
    ];
    // Pinned: the format is part of the interface, and a change must be deliberate.
    let expected = finding_ids(&findings);
    assert_eq!(expected, ["QV647TGPR", "E1G7CWHXSF4J", "E1G7CWHXQC8S"]);
    // The ids 0.1.1 gave the same findings still name them.
    for (i, old) in ["QV647TGPR", "E1G7CWHXSV", "E1G7CWHXQ7"].iter().enumerate() {
        assert_eq!(resolve_id(old, &expected), Ok(i), "{old}");
    }
    let results: Vec<Vec<String>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..8).map(|_| s.spawn(|| finding_ids(&findings))).collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert!(results.iter().all(|r| *r == expected));
}

#[test]
fn ids_do_not_change_with_edits_that_leave_the_finding_alone() {
    check("ids_do_not_change_with_edits_that_leave_the_finding_alone", 200, |g| {
        let before = findings(g);
        let ids = finding_ids(&before);
        let shift = g.int_in(1..=500);
        let renamed_from = *g.pick(&PATHS);
        let renamed_to = *g.pick(&["moved/main.go", "lib/c.py", "z.ts"]);
        let dropped = if before.is_empty() { None } else { Some(g.index(before.len())) };

        // Code moved down, reformatted, a file renamed, another finding fixed.
        let mut after: Vec<(usize, Finding)> = before
            .iter()
            .cloned()
            .enumerate()
            .filter(|(i, _)| Some(*i) != dropped)
            .map(|(i, mut f)| {
                f.span = Span::new(f.span.start + shift, f.span.end + shift);
                if f.path == renamed_from {
                    f.path = renamed_to.into();
                }
                (i, f)
            })
            .collect();
        after.sort_by(|(_, a), (_, b)| (&a.path, a.span).cmp(&(&b.path, b.span)));
        let now: Vec<Finding> = after.iter().map(|(_, f)| f.clone()).collect();
        let new_ids = finding_ids(&now);
        for ((i, f), new_id) in after.iter().zip(&new_ids) {
            if alone(&before, &before[*i]) && alone(&now, f) {
                assert_eq!(&ids[*i], new_id, "{f:?}");
            } else {
                // Copies of the same code in several files share the first 8 symbols.
                assert_eq!(ids[*i][..BODY_LENGTH], new_id[..BODY_LENGTH]);
            }
        }
    });
}

#[test]
fn reformatting_keeps_the_identity_and_so_the_id() {
    let a = made("a.go", RULES[0], "main", "if ok == true {\n\treturn\n}", 0, 3);
    let b = made("a.go", RULES[0], "main", "if ok == true {   return }", 0, 40);
    assert_eq!(finding_ids(&[a]), finding_ids(&[b]));
}

#[test]
fn a_rename_changes_only_ids_of_code_that_is_in_several_files() {
    let x = |path: &str| made(path, RULES[1], "f", "x is 1", 0, 4);
    let y = |path: &str| made(path, RULES[0], "main", "x = x", 0, 9);
    let before = finding_ids(&[x("a.py"), y("a.py"), x("b.py")]);
    let after = finding_ids(&[x("b.py"), x("c.py"), y("c.py")]);
    assert_eq!(before[1], after[2], "code in one file keeps its id");
    assert_eq!(before[2], after[0], "the copy in the file that kept its name keeps its id");
    assert_ne!(before[0], after[1], "the renamed copy is told apart by its new path");
    assert_eq!(before[0][..BODY_LENGTH], after[1][..BODY_LENGTH]);
}

#[test]
fn a_copy_in_another_file_extends_the_id_and_the_old_id_lists_both() {
    let x = |path: &str| made(path, RULES[1], "f", "x is 1", 0, 4);
    let alone = finding_ids(&[x("a.py")]);
    assert_eq!(alone[0].len(), ID_LENGTH);
    let both = finding_ids(&[x("a.py"), x("b.py")]);
    assert!(
        both.iter()
            .all(|id| id.len() == ID_LENGTH + PATH_SYMBOLS && id[..BODY_LENGTH] == alone[0][..BODY_LENGTH])
    );
    assert_eq!(resolve_id(&alone[0], &both), Err(IdError::Ambiguous(alone[0].clone(), both.clone())));
    assert_eq!(
        resolve_id(&alone[0][..BODY_LENGTH], &both),
        Err(IdError::Ambiguous(alone[0][..8].into(), both.clone()))
    );
    // When the copy goes, the id is the short one again.
    assert_eq!(finding_ids(&[x("a.py")]), alone);
}

#[test]
fn findings_with_equal_paths_and_identities_are_still_told_apart() {
    let x = |start| made("a.py", RULES[1], "f", "x is 1", 0, start);
    let ids = finding_ids(&[x(1), x(9), x(20)]);
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), 3, "{ids:?}");
}

/// A fingerprint whose first `shared` bytes are those of `seed`'s, the rest from `rest`.
fn colliding(seed: u8, shared: usize, rest: u64) -> Fingerprint {
    let mut bytes = [seed; 32];
    let mut rng = Rng::new(rest);
    rng.fill(&mut bytes[shared..]);
    Fingerprint::from_bytes(bytes)
}

#[test]
fn ids_whose_first_symbols_collide_are_lengthened_and_no_others() {
    for_each_seed(200, |seed| {
        let mut rng = Rng::new(seed);
        // 5 shared bytes are the 8 symbols of the shortest id.
        let shared = 5 + rng.index(10);
        let mut hashes: Vec<Fingerprint> =
            (0..2 + rng.index(4)).map(|k| colliding(7, shared, seed * 16 + k as u64)).collect();
        let others: Vec<Fingerprint> =
            (0..rng.index(20)).map(|k| colliding(0, 0, seed * 64 + k as u64)).collect();
        hashes.extend(&others);
        let paths: Vec<&str> = hashes.iter().map(|_| *rng.pick(&PATHS)).collect();
        let ids = ids_of_hashes(&hashes, &paths);
        let colliding_ids = ids.len() - others.len();
        let minimum = shared * 8 / 5 + 1;
        for id in &ids[..colliding_ids] {
            assert!(id.len() > minimum, "{id} has {} symbols, collides in {minimum}", id.len());
            assert!(is_well_formed(id));
        }
        for (k, id) in ids[colliding_ids..].iter().enumerate() {
            assert_eq!(*id, ids_of_hashes(&others[k..=k], &paths[colliding_ids + k..=colliding_ids + k])[0]);
        }
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(resolve_id(id, &ids), Ok(i));
        }
    });
}

#[test]
fn every_single_substitution_and_transposition_is_rejected() {
    for_each_seed(40, |seed| {
        let mut rng = Rng::new(seed);
        let hashes: Vec<Fingerprint> =
            (0..=rng.index(30)).map(|k| colliding(0, 0, seed * 32 + k as u64)).collect();
        // Every other finding shares the identity of the one before, for longer ids.
        let hashes: Vec<Fingerprint> = hashes.iter().flat_map(|&h| [h, h]).collect();
        let paths: Vec<&str> = (0..hashes.len()).map(|k| PATHS[k % 2]).collect();
        let ids = ids_of_hashes(&hashes, &paths);
        for id in &ids {
            let text = id.as_bytes();
            for i in 0..text.len() {
                for &other in ALPHABET {
                    if other == text[i] {
                        continue;
                    }
                    let mut typo = text.to_vec();
                    typo[i] = other;
                    let typo = String::from_utf8(typo).unwrap();
                    assert!(!is_well_formed(&typo), "{id} -> {typo}");
                    assert_eq!(resolve_id(&typo, &ids), Err(IdError::Mistyped(typo.clone())));
                }
                for j in i + 1..text.len().min(i + 31) {
                    if text[i] != text[j] {
                        let mut swapped = text.to_vec();
                        swapped.swap(i, j);
                        let swapped = String::from_utf8(swapped).unwrap();
                        assert!(!is_well_formed(&swapped), "{id} -> {swapped}");
                    }
                }
            }
        }
    });
}

#[test]
fn ids_resolve_from_any_spelling_and_unique_prefix() {
    check("ids_resolve_from_any_spelling_and_unique_prefix", 200, |g| {
        let findings = findings(g);
        let ids = finding_ids(&findings);
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(resolve_id(id, &ids), Ok(i));
            assert_eq!(resolve_id(&id.to_lowercase(), &ids), Ok(i));
            assert_eq!(resolve_id(&format!(" {}-{} ", &id[..4], &id[4..]), &ids), Ok(i));
            let misread: String = id
                .chars()
                .map(|c| match c {
                    '1' => 'l',
                    '0' => 'O',
                    c => c,
                })
                .collect();
            assert_eq!(resolve_id(&misread, &ids), Ok(i));
            for length in MIN_PREFIX..=BODY_LENGTH {
                let prefix = &id[..length];
                let matching: Vec<String> =
                    ids.iter().filter(|other| other.starts_with(prefix)).cloned().collect();
                match matching.len() {
                    1 => assert_eq!(resolve_id(prefix, &ids), Ok(i)),
                    _ => {
                        assert_eq!(
                            resolve_id(prefix, &ids),
                            Err(IdError::Ambiguous(prefix.into(), matching))
                        );
                    }
                }
            }
        }
    });
}

#[test]
fn bad_ids_say_what_is_wrong() {
    let ids = finding_ids(&[made("a.go", RULES[0], "main", "x = x", 0, 0)]);
    let id = &ids[0];
    assert_eq!(resolve_id("7KQ", &ids), Err(IdError::Malformed("7KQ".into())));
    assert_eq!(resolve_id("7KQU", &ids), Err(IdError::Malformed("7KQU".into())));
    assert_eq!(resolve_id("7K*Q3", &ids), Err(IdError::Malformed("7K*Q3".into())));
    assert_eq!(resolve_id("----", &ids), Err(IdError::Malformed("----".into())));
    let other = if id.starts_with('Z') { "YYYY" } else { "ZZZZ" };
    assert_eq!(resolve_id(other, &ids), Err(IdError::NotFound(other.into())));
    let mut typo: Vec<char> = id.chars().collect();
    typo.swap(1, 2);
    let typo: String = typo.into_iter().collect();
    if typo != *id {
        assert_eq!(resolve_id(&typo, &ids), Err(IdError::Mistyped(typo.clone())));
        assert!(IdError::Mistyped(typo).to_string().contains("check symbol"));
    }
    // An old hexadecimal id is rejected, not matched.
    assert!(resolve_id("f5c92248", &ids).is_err());
    // A well-formed id of a finding that is gone.
    let gone = finding_ids(&[made("a.go", RULES[0], "main", "y = y", 0, 0)]);
    if gone[0][..BODY_LENGTH] != id[..BODY_LENGTH] {
        assert_eq!(resolve_id(&gone[0], &ids), Err(IdError::NotFound(gone[0].clone())));
    }
}

#[test]
fn the_id_hash_is_its_own_domain() {
    let id = identity(RULES[0], "main", "x = x", 0);
    assert_ne!(id_hash(id), id);
}

#[test]
fn an_id_given_to_several_findings_names_none_of_them() {
    // Ids gathered from checks of different scopes: each copy alone had the short id.
    let x = |path: &str| made(path, RULES[1], "f", "x is 1", 0, 4);
    let a = finding_ids(&[x("a.py")]).remove(0);
    let b = finding_ids(&[x("b.py")]).remove(0);
    assert_eq!(a, b);
    let gathered = [a.clone(), b];
    assert_eq!(resolve_id(&a, &gathered), Err(IdError::Ambiguous(a.clone(), gathered.to_vec())));
    assert_eq!(
        resolve_id(&a.to_lowercase(), &gathered),
        Err(IdError::Ambiguous(a.to_lowercase(), gathered.to_vec()))
    );
}

#[test]
fn the_key_of_an_id_is_where_every_id_it_can_name_starts() {
    check("the_key_of_an_id_is_where_every_id_it_can_name_starts", 200, |g| {
        let findings = findings(g);
        let ids = finding_ids(&findings);
        for id in &ids {
            for input in
                [id.clone(), id.to_lowercase(), id[..MIN_PREFIX].to_owned(), id[..BODY_LENGTH].to_owned()]
            {
                let key = id_key(&input).expect("an id has a key");
                assert!(key.len() <= BODY_LENGTH);
                if let Ok(i) = resolve_id(&input, &ids) {
                    assert!(ids[i].starts_with(&key), "{input} -> {} outside {key}", ids[i]);
                }
            }
        }
    });
    assert_eq!(id_key("7kq"), None);
    assert_eq!(id_key("7K*Q3"), None);
    assert_eq!(id_key("7kq3-m9xp-r"), Some("7KQ3M9XP".into()));
}

/// The identity and path of a finding, as [`resolve_id_in`] asks for them.
fn of<'a>(findings: &'a [Finding]) -> impl Fn(usize) -> (Fingerprint, &'a str) {
    |i| (findings[i].identity, findings[i].path.as_str())
}

#[test]
fn findings_without_copies_keep_the_short_id_and_copies_get_the_longer_one() {
    check("findings_without_copies_keep_the_short_id_and_copies_get_the_longer_one", 300, |g| {
        let findings = findings(g);
        let ids = finding_ids(&findings);
        for (f, id) in findings.iter().zip(&ids) {
            if alone(&findings, f) {
                // The id it has in a report of itself alone, which is the id 0.1.1 gave.
                assert_eq!(*id, finding_ids(std::slice::from_ref(f))[0], "{f:?}");
                assert_eq!(id.len(), ID_LENGTH);
            } else {
                assert!(id.len() >= ID_LENGTH + PATH_SYMBOLS, "{id}");
            }
        }
    });
}

#[test]
fn the_id_of_a_copy_does_not_depend_on_the_other_files_of_the_report() {
    check("the_id_of_a_copy_does_not_depend_on_the_other_files_of_the_report", 300, |g| {
        let all = findings(g);
        let all_ids = finding_ids(&all);
        // A report of part of the tree: a check of some files, or the tree after some went.
        let kept: Vec<usize> = (0..all.len()).filter(|_| g.int_in(0..=1) == 1).collect();
        let part: Vec<Finding> = kept.iter().map(|&i| all[i].clone()).collect();
        let part_ids = finding_ids(&part);
        for (k, &i) in kept.iter().enumerate() {
            let (f, whole, here) = (&all[i], &all_ids[i], &part_ids[k]);
            if !alone(&part, f) {
                let shared = BODY_LENGTH + PATH_SYMBOLS;
                assert_eq!(whole[..shared], here[..shared], "{f:?}");
            }
            // The id of the bigger report names the finding in the part, and the other way.
            assert_eq!(resolve_id_in(whole, &part_ids, of(&part)), Ok(k), "{whole} in {part_ids:?}");
            match resolve_id_in(here, &all_ids, of(&all)) {
                Ok(j) => assert_eq!(j, i, "{here} in {all_ids:?}"),
                // The short id of a copy alone in the part names every copy of the tree.
                Err(IdError::Ambiguous(_, candidates)) => {
                    assert!(here.len() < whole.len() && candidates.contains(whole), "{here} {candidates:?}");
                }
                Err(e) => panic!("{here} in {all_ids:?}: {e}"),
            }
        }
    });
}
