//! Every detector on an example of its own.
//!
//! Examples of credentials with a format are made from the template at test time, from
//! random characters of the right classes, so the source holds no string that looks like a
//! credential to this pack or to any other scanner. Each must be found, with a message that
//! does not show it, and a string one character too long must not be.

use tx0_rule::testing::{check_example, run};
use tx0_testkit::Rng;

use crate::detectors::{Custom, How, SPECS};
use crate::pattern::{Piece, pieces};
use crate::{Detector, pack_with};

fn generate(rng: &mut Rng, template: &str) -> String {
    let mut out = Vec::new();
    for piece in pieces(template) {
        match piece {
            Piece::Literal(l) => out.extend_from_slice(&l),
            Piece::Run { class, min, max } => {
                let n = if max > min + 64 { min + 12 } else { usize::midpoint(min, max) };
                // A percent sign would make `%s` and the like, which read as placeholders.
                let members: Vec<u8> = class.members().into_iter().filter(|&b| b != b'%').collect();
                for _ in 0..n {
                    out.push(*rng.pick(&members));
                }
            }
        }
    }
    String::from_utf8(out).expect("templates are ASCII")
}

/// A GitHub-style token with a valid checksum.
fn github(rng: &mut Rng, prefix: &str) -> String {
    let alnum: Vec<u8> = (0u8..128).filter(u8::is_ascii_alphanumeric).collect();
    let random: String = (0..30).map(|_| char::from(*rng.pick(&alnum))).collect();
    let mut token = format!("{prefix}{random}000000");
    // Find the checksum by asking the checker for each candidate would be slow; compute it.
    let check = crate::verify::tests_support::checksum(random.as_bytes());
    token.replace_range(token.len() - 6.., &check);
    token
}

fn detector(index: usize) -> Detector {
    Detector::new(index, &SPECS[index])
}

fn findings(index: usize, text: &str) -> Vec<String> {
    let pack = pack_with(Vec::new());
    run(&pack, &detector(index), text).findings.into_iter().map(|f| f.message).collect()
}

#[test]
fn every_format_is_found_and_masked() {
    let mut rng = Rng::new(7);
    for (index, spec) in SPECS.iter().enumerate() {
        let How::Format { templates, check, .. } = &spec.how else { continue };
        for template in *templates {
            let secret = if check.is_some() && spec.id.ends_with("-token") && template.ends_with("{alnum:36}")
            {
                github(&mut rng, &template[..4])
            } else {
                generate(&mut rng, template)
            };
            let text = format!("first = 1\nvalue_1 = \"{secret}\" // want \"{}\"\nlast = 2\n", spec.what);
            let pack = pack_with(Vec::new());
            check_example(&pack, &detector(index), &text);
            for message in findings(index, &text) {
                assert!(!message.contains(&secret[secret.len().min(6)..]), "{}: {message}", spec.id);
            }
        }
    }
}

#[test]
fn longer_strings_of_the_same_characters_are_not_formats() {
    let mut rng = Rng::new(11);
    for (index, spec) in SPECS.iter().enumerate() {
        let How::Format { templates, .. } = &spec.how else { continue };
        for template in *templates {
            let Some(Piece::Run { class, max, .. }) = pieces(template).last().cloned() else { continue };
            if max > 1000 {
                continue;
            }
            let mut secret = generate(&mut rng, template);
            // Fill the last run to its maximum, then one more.
            let members = class.members();
            let pieces = pieces(template);
            let Piece::Run { min, .. } = pieces[pieces.len() - 1] else { unreachable!() };
            let n = if max > min + 64 { min + 12 } else { usize::midpoint(min, max) };
            for _ in n..=max {
                secret.push(char::from(*rng.pick(&members)));
            }
            let text = format!("value_1 = \"{secret}\"\n");
            assert!(findings(index, &text).is_empty(), "{}: {secret}", spec.id);
        }
    }
}

#[test]
fn every_named_value_is_found() {
    let mut rng = Rng::new(13);
    for (index, spec) in SPECS.iter().enumerate() {
        let How::Named { words, value } = &spec.how else { continue };
        for word in *words {
            // Values without a digit read as identifiers; real keys of these shapes have digits.
            let secret = std::iter::repeat_with(|| generate(&mut rng, value))
                .find(|s| s.bytes().any(|b| b.is_ascii_digit()))
                .expect("digits come up");
            let name = format!("{}_key", word.trim_end_matches('_'));
            let text = format!("{name} = \"{secret}\" // want \"{}\"\nother_key = \"{secret}\"\n", spec.what);
            let pack = pack_with(Vec::new());
            check_example(&pack, &detector(index), &text);
        }
    }
}

fn custom(id: &str) -> usize {
    SPECS
        .iter()
        .position(|s| s.id == id && matches!(s.how, How::Custom(_)))
        .unwrap_or_else(|| panic!("no detector {id}"))
}

fn example(id: &str, text: &str) {
    let pack = pack_with(Vec::new());
    check_example(&pack, &detector(custom(id)), text);
}

/// Base64 of random bytes, long enough for a key body.
fn body(rng: &mut Rng, len: usize) -> String {
    let alphabet: Vec<u8> =
        (0u8..128).filter(|b| b.is_ascii_alphanumeric() || *b == b'+' || *b == b'/').collect();
    (0..len).map(|_| char::from(*rng.pick(&alphabet))).collect()
}

#[test]
fn private_keys() {
    let mut rng = Rng::new(17);
    for (id, label) in [
        ("private-key-rsa", "RSA PRIVATE KEY"),
        ("private-key-ec", "EC PRIVATE KEY"),
        ("private-key-openssh", "OPENSSH PRIVATE KEY"),
        ("private-key-pkcs8", "PRIVATE KEY"),
        ("private-key-encrypted", "ENCRYPTED PRIVATE KEY"),
        ("private-key-dsa", "DSA PRIVATE KEY"),
        ("private-key-pgp", "PGP PRIVATE KEY BLOCK"),
        ("private-key-ssh2", "SSH2 ENCRYPTED PRIVATE KEY"),
    ] {
        let dashes = "-----";
        let key = format!(
            "{dashes}BEGIN {label}{dashes}\n{}\n{}\n{dashes}END {label}{dashes}",
            body(&mut rng, 64),
            body(&mut rng, 40)
        );
        let index = custom(id);
        assert_eq!(findings(index, &format!("{key}\n")).len(), 1, "{id}");
        // Escaped in a string literal.
        let escaped = key.replace('\n', "\\n");
        example(id, &format!("key = \"{escaped}\" // want \"is written here\"\n"));
        // Documentation that shows a line of the key and elides the rest.
        for elision in ["...", "\u{2026}", "<redacted>", "[...]"] {
            let doc = format!(
                "{dashes}BEGIN {label}{dashes}\n{}\n{elision}\n{dashes}END {label}{dashes}\n",
                body(&mut rng, 64)
            );
            assert!(findings(index, &doc).is_empty(), "{id} {elision}");
        }
        // Documentation that shows only the frame.
        assert!(
            findings(index, &format!("{dashes}BEGIN {label}{dashes}\n...\n{dashes}END {label}{dashes}\n"))
                .is_empty()
        );
    }
}

#[test]
fn putty_and_base64_keys() {
    let mut rng = Rng::new(19);
    let putty = format!(
        "{}2: ssh-rsa // want \"PuTTY private key\"\nEncryption: none\nPublic-Lines: 1\n{}\nPrivate-Lines: 2\n{}\n{}\nPrivate-MAC: 00\n",
        concat!("PuTTY-User-", "Key-File-"),
        body(&mut rng, 60),
        body(&mut rng, 64),
        body(&mut rng, 20)
    );
    example("private-key-putty", &putty);
    let pem = format!(
        "{}BEGIN RSA PRIVATE KEY-----\n{}\n-----END RSA PRIVATE KEY-----\n",
        "-----",
        body(&mut rng, 80)
    );
    let encoded = crate::verify::tests_support::encode(pem.as_bytes());
    example(
        "private-key-base64",
        &format!("client-key-data: {encoded} // want \"base64-encoded private key\"\n"),
    );
}

#[test]
fn json_web_tokens() {
    let mut rng = Rng::new(23);
    let part = |s: &str| crate::verify::tests_support::encode_url(s.as_bytes());
    let signature = body(&mut rng, 43).replace(['+', '/'], "x");
    let token = format!(
        "{}.{}.{signature}",
        part("{\"alg\":\"HS256\",\"typ\":\"JWT\"}"),
        part("{\"sub\":\"svc-42\",\"role\":\"admin\"}")
    );
    let unsigned = format!("{}.{}.{signature}", part("{\"alg\":\"none\"}"), part("{\"sub\":\"svc-42\"}"));
    let sample = format!("{}.{}.{signature}", part("{\"alg\":\"HS256\"}"), part("{\"name\":\"John Doe\"}"));
    example(
        "jwt",
        &format!(
            "auth = \"{token}\" // want \"JSON Web Token\"\nother = \"{unsigned}\"\nthird = \"{sample}\"\n"
        ),
    );
}

#[test]
fn passwords_in_urls_and_connection_strings() {
    example(
        "postgres-url-password",
        "DATABASE_URL=postgres://app:Vq8rT2mZx4@db.internal.corp:5432/app // want \"PostgreSQL URL\"\n\
         LOCAL=postgres://postgres:postgres@localhost/app\n\
         TEMPLATE=postgres://${USER}:${PASSWORD}@db.internal.corp/app\n\
         DOCS=postgres://user:password@host/db\n",
    );
    example(
        "mongodb-url-password",
        "uri: mongodb+srv://ops:K7wq2PzLx9@cluster0.mongodb.net/ // want \"MongoDB URL\"\n",
    );
    example(
        "redis-url-password",
        "url = \"redis://:Zt4kW9qPm2@cache.prod.corp:6379/0\" // want \"Redis URL\"\n",
    );
    example(
        "http-url-password",
        "git clone https://deploy:h7Ty2kQw9xZ@git.corp.net/repo.git // want \"HTTP URL\"\n",
    );
    example(
        "jdbc-password",
        "url=jdbc:sqlserver://sql.corp.net:1433;databaseName=app;user=svc;password=Qx7mT4zR9w // want \"JDBC URL\"\n",
    );
    example(
        "connection-string-password",
        "\"Server=sql.corp.net;Database=app;User Id=svc;Password=Qx7mT4zR9w;\" // want \"connection string\"\n\
         \"Server=(localdb)\\\\mssqllocaldb;Database=app;User Id=sa;Password=Qx7mT4zR9w;\"\n",
    );
}

#[test]
fn credentials_in_headers_and_tool_files() {
    let basic = crate::verify::tests_support::encode(b"deploy:Wq8zT3mKx2");
    example(
        "basic-auth-header",
        &format!("curl -H 'Authorization: Basic {basic}' https://x // want \"basic authentication\"\n"),
    );
    example(
        "bearer-token",
        "-H \"Authorization: Bearer q8Zr2LmXv0TbN4wK7sJd1FhYp3Gc6\" // want \"bearer token\"\n-H \"Authorization: Bearer $TOKEN\"\n",
    );
    example("netrc-password", "machine api.corp.net login deploy password Wq8zT3mKx2 // want \"netrc\"\n");
    let auth = crate::verify::tests_support::encode(b"robot:Wq8zT3mKx2");
    example(
        "docker-registry-auth",
        &format!(
            "{{\n  \"auths\": {{\n    \"registry.corp.net\": {{\n      \"auth\": \"{auth}\" // want \"Docker client\"\n    }}\n  }}\n}}\n"
        ),
    );
    example(
        "npm-registry-auth",
        "//registry.npmjs.org/:_authToken=Zq8Tr2LmXv0bN4wK7sJd1FhY // want \"npm registry\"\n//npm.corp/:_authToken=${NPM_TOKEN}\n",
    );
}

#[test]
fn service_account_keys_and_signatures() {
    let mut rng = Rng::new(29);
    let key = format!("-----BEGIN PRIVATE KEY-----\\n{}\\n-----END PRIVATE KEY-----\\n", body(&mut rng, 80));
    example(
        "gcp-service-account-key",
        &format!(
            "{{\"type\": \"service_account\", \"project_id\": \"p\",\n\"private_key\": \"{key}\", // want \"service account\"\n\"client_email\": \"x\"}}\n"
        ),
    );
    example(
        "azure-sas-token",
        "https://acct.blob.core.windows.net/c?sv=2022-11-02&se=2030-01-01&sp=r&sig=q8Zr2LmXv0TbN4wK7sJd1FhYp3Gc6Wq8zT3mKx2%3D // want \"shared access signature\"\n",
    );
}

#[test]
fn assignments_to_secret_names() {
    example(
        "hardcoded-password",
        "db_password = \"Tr0ub4dor&3x\" // want \"password is written here\"\n\
         password_field = \"Tr0ub4dor&3x\"\n\
         password = os.environ[\"DB_PASSWORD\"]\n\
         password = \"changeme\"\n\
         if password == \"Tr0ub4dor&3x\": pass\n",
    );
    example("hardcoded-secret", "CLIENT_SECRET: \"q8Zr2LmXv0TbN4wK\" // want \"secret is written here\"\n");
    example("hardcoded-token", "authToken: 'q8Zr2LmXv0TbN4wK7sJd1FhY' // want \"token is written here\"\n");
    example(
        "hardcoded-api-key",
        "{\"apiKey\": \"q8Zr2LmXv0TbN4wK7sJd1FhY\"} // want \"API key is written here\"\n",
    );
    example(
        "hardcoded-private-key",
        "private_key = \"9f8e7d6c5b4a39281706f5e4d3c2b1a0\" // want \"private key value\"\n",
    );
}

#[test]
fn bare_values_count_only_in_configuration_files() {
    let text = b"API_TOKEN=q8Zr2LmXv0TbN4wK7sJd1FhY\n";
    assert_eq!(crate::scan::scan(text, true, &crate::scan::Enabled::all()).len(), 1);
    assert!(crate::scan::scan(text, false, &crate::scan::Enabled::all()).is_empty());
    assert!(crate::scan::takes_bare_values("deploy/.env.production"));
    assert!(!crate::scan::takes_bare_values("src/settings.py"));
}

#[test]
fn rules_are_well_formed() {
    let rules = crate::rules();
    let mut summaries: Vec<String> = rules.iter().map(|r| r.info().summary.clone()).collect();
    summaries.sort();
    summaries.dedup();
    assert_eq!(summaries.len(), rules.len(), "summaries are unique");
    for rule in &rules {
        let info = rule.info();
        let id = info.id.strip_prefix("tx0/secrets:").expect("prefix");
        assert!(id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'), "{id}");
    }
    let _ = Custom::Jwt;
}

#[test]
fn code_is_read_only_in_its_long_tokens_and_comments() {
    use crate::scan::{Enabled, scan, scan_tree};
    let mut rng = Rng::new(3);
    let token = github(&mut rng, "ghp_");
    let text = format!(
        "package main\n\n// the old key {token} was revoked\nfunc main() {{\n\tkey := \"{token}\"\n\tuse(key, {{}})\n}}\n"
    );
    let default = Enabled::of((0..SPECS.len()).filter(|&i| SPECS[i].tier == tx0_config::Tier::Default));
    let tree = tx0_go::parse(text.as_bytes());
    let within = scan_tree(&tree, text.as_bytes(), false, &default);
    assert_eq!(within.len(), 2, "{within:?}");
    assert_eq!(within, scan(text.as_bytes(), false, &default));
    // Detectors that look at names read the whole file.
    let all = Enabled::all();
    assert_eq!(scan_tree(&tree, text.as_bytes(), false, &all), scan(text.as_bytes(), false, &all));
}

/// The note does not claim the secret is in the history: the rule cannot know whether the
/// file was ever committed.
#[test]
fn the_note_does_not_claim_a_commit() {
    let pack = pack_with(Vec::new());
    let text = "db_password = \"Tr0ub4dor&3x\"\n";
    let found = run(&pack, &detector(custom("hardcoded-password")), text).findings;
    assert_eq!(found.len(), 1);
    assert!(
        found[0].notes[0]
            .starts_with("move it to a secret store or the environment; if it was ever committed")
    );
    assert!(!found[0].notes[0].contains(": it is in the history"));
}
