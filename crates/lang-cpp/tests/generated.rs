//! Generated programs parse without errors, deterministically, and define what they were
//! generated to define.

mod support;

use support::generate::Program;
use support::reference;
use tx0_testkit::for_each_seed;

#[test]
fn generated_programs_parse_cleanly() {
    for_each_seed(500, |seed| {
        let (text, defined) = Program::random(seed).render_with_definitions(seed);
        let tree = support::check_clean(&text);
        assert_eq!(tree, tx0_cpp::parse(text.as_bytes()), "parsing is deterministic");
        let definitions = reference::definitions(&tree);
        let lines: Vec<u32> = definitions.iter().map(|def| def.first_line).collect();
        assert_eq!(definitions.len(), defined.len(), "definitions of {defined:?} at {lines:?} in\n{text}");
    });
}
