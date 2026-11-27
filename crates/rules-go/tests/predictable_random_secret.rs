mod common;

use common::example;

#[test]
fn predictable_random_secret() {
    example(
        "predictable-random-secret",
        r#"package p

import (
	"fmt"
	"math/rand"
)

type session struct{ token string }

func newToken() string {
	return fmt.Sprintf("%x", rand.Int63()) // want "`newToken` is made from `math/rand`, whose values can be predicted"
}

func f(s *session) int {
	s.token = fmt.Sprint(rand.Int()) // want "`token` is made from `math/rand`, whose values can be predicted"
	apiKey := rand.Int63() // want "`apiKey` is made from `math/rand`, whose values can be predicted"
	jitter := rand.Intn(100)
	key := rand.Intn(10)
	return jitter + key + int(apiKey)
}
"#,
    );
}
