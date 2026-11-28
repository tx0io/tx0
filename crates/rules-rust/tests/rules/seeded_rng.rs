use crate::common::example;

#[test]
fn rng_seeded_with_constant() {
    example(
        "rng-seeded-with-constant",
        r#"
fn f(seed: u64) {
    let a = StdRng::seed_from_u64(42); // want "the generator is seeded with a constant"
    let b = StdRng::from_seed([0; 32]); // want "seeded with a constant"
    let c = StdRng::seed_from_u64(seed);
}
"#,
    );
}
