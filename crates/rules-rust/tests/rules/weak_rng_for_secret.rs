use crate::common::example;

#[test]
fn weak_rng_for_secret() {
    example(
        "predictable-secret",
        r#"
use rand::rngs::SmallRng;

fn new_session() -> Session {
    let session_token = fastrand::u128(..); // want "`session_token` is made with `fastrand`"
    Session { csrf_token: fastrand::u64(..), id: fastrand::u32(..) } // want "`csrf_token` is made with `fastrand`"
}

fn generate_password(len: usize) -> String {
    (0..len).map(|_| fastrand::alphanumeric()).collect() // want "`generate_password` is made with `fastrand`"
}

fn salt() -> [u8; 16] {
    let mut rng = SmallRng::from_entropy();
    let mut salt = [0u8; 16];
    salt = SmallRng::seed_from_u64(7).gen(); // want "`salt` is made with `SmallRng`"
    salt
}

fn jitter() -> u64 {
    let delay = fastrand::u64(0..100);
    delay
}

fn tokens_for_test() -> Vec<u32> {
    let tokens: Vec<u32> = (0..10).map(|_| rand::random()).collect();
    tokens
}

#[cfg(test)]
mod tests {
    #[test]
    fn random_token() {
        let token = fastrand::u64(..);
    }
}
"#,
    );
}
