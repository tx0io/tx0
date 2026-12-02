mod common;

use common::example;

#[test]
fn hardcoded_jwt_key() {
    example(
        "hardcoded-jwt-key",
        r#"package p

import (
	"os"

	"github.com/golang-jwt/jwt/v5"
)

var jwtSecret = []byte("change-me-0123456789")

func sign(claims jwt.MapClaims) (string, error) {
	token := jwt.NewWithClaims(jwt.SigningMethodHS256, claims)
	if _, err := token.SignedString([]byte("inline-secret")); err != nil { // want "this token key is fixed in the source"
		return "", err
	}
	if _, err := token.SignedString([]byte(os.Getenv("JWT_KEY"))); err != nil {
		return "", err
	}
	return token.SignedString(jwtSecret) // want "this token key is fixed in the source"
}

func parse(raw string) (*jwt.Token, error) {
	return jwt.Parse(raw, func(t *jwt.Token) (interface{}, error) {
		return []byte("inline-secret"), nil // want "this token key is fixed in the source"
	})
}
"#,
    );
}
