mod common;

use common::example;

#[test]
fn hardcoded_credential() {
    example(
        "hardcoded-credential",
        r#"package p

type config struct {
	APIKey   string
	Password string
}

const dbPassword = "s3cr3tP4ss" // want "`dbPassword` is given a credential written into the source"

func f(c *config) config {
	c.APIKey = "AKia4XK2pq7Z" // want "`APIKey` is given a credential written into the source"
	token := "ghp_9fK2mQ7xL0aZ" // want "`token` is given a credential written into the source"
	passwordEnv := "DB_PASSWORD"
	tokenFile := "/var/run/token"
	_, _, _ = token, passwordEnv, tokenFile
	return config{
		APIKey:   "Zx9-Q7vB2mK4", // want "`APIKey` is given a credential written into the source"
		Password: "changeme",
	}
}
"#,
    );
}
