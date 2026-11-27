//! Helpers shared by the tests.

#![allow(dead_code)]

pub(crate) mod gcc;

use std::sync::{Arc, OnceLock};

use tx0_c_preprocess::{Config, Profile, Session, Std, Unit, tokenize};

pub(crate) fn profile() -> Arc<Profile> {
    static PROFILE: OnceLock<Arc<Profile>> = OnceLock::new();
    PROFILE.get_or_init(|| Arc::new(Profile::gcc())).clone()
}

/// A configuration with the built-in profile and the given standard.
pub(crate) fn config(std: &str) -> Config {
    let mut config = Config::new(profile());
    config.std = Std::parse(std).expect("a standard");
    config
}

/// The tokens of `text`, separated by single spaces.
pub(crate) fn normalize(text: &str) -> String {
    tokenize(text.as_bytes()).into_iter().map(|(_, r)| &text[r]).collect::<Vec<_>>().join(" ")
}

/// Preprocesses `source` as `/t/main.c`, with the files in `headers` beside it.
pub(crate) fn preprocess_with(std: &str, source: &str, headers: &[(&str, &str)]) -> (Session, Unit) {
    let mut session = Session::new();
    session.add_file("/t/main.c", source);
    for (name, text) in headers {
        session.add_file(format!("/t/{name}"), text);
    }
    let unit = session.preprocess(&config(std), "/t/main.c".as_ref());
    (session, unit)
}

/// The output of `source`, tokens separated by single spaces.
pub(crate) fn expand(source: &str) -> String {
    let (session, unit) = preprocess_with("gnu17", source, &[]);
    unit.text(&session)
}

pub(crate) fn expand_std(std: &str, source: &str) -> String {
    let (session, unit) = preprocess_with(std, source, &[]);
    unit.text(&session)
}
