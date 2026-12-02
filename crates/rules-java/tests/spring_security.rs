mod common;

use common::example;

#[test]
fn sample_user_in_code() {
    example(
        "sample-user-in-code",
        r#"
import org.springframework.context.annotation.Bean;
import org.springframework.security.core.userdetails.User;
import org.springframework.security.core.userdetails.UserDetails;
import org.springframework.security.provisioning.InMemoryUserDetailsManager;

class SecurityConfig {
  @Bean
  InMemoryUserDetailsManager users() {
    UserDetails admin = User.withDefaultPasswordEncoder() // want "this user's password is written in the code"
        .username("admin")
        .password("admin")
        .roles("ADMIN")
        .build();
    UserDetails reader = User.withUsername("reader").password("{bcrypt}$2a$10$abc").roles("USER").build();
    return new InMemoryUserDetailsManager(admin, reader);
  }
}
"#,
    );
}

#[test]
fn jwt_without_verification() {
    example(
        "jwt-without-verification",
        r#"
import com.auth0.jwt.JWT;
import com.auth0.jwt.interfaces.DecodedJWT;
import io.jsonwebtoken.Claims;
import io.jsonwebtoken.Jwts;
import java.security.Key;

class Tokens {
  String user(String token) {
    DecodedJWT jwt = JWT.decode(token); // want "`JWT.decode` reads the token without checking its signature"
    return jwt.getSubject();
  }

  long expiry(String token) {
    return JWT.decode(token).getExpiresAt().getTime();
  }

  Object claims(String token) {
    return Jwts.parser().unsecured().build().parse(token); // want "this parser accepts tokens without a signature"
  }

  Object legacy(String token) {
    return Jwts.parser().parse(token); // want "this parser has no key"
  }

  Claims plain(String token) {
    return Jwts.parserBuilder().build().parseClaimsJwt(token).getBody(); // want "this parser accepts tokens without a signature"
  }

  Claims signed(String token, Key key) {
    return Jwts.parser().verifyWith(key).build().parseSignedClaims(token).getPayload();
  }

  Object keyed(String token, Key key) {
    return Jwts.parser().setSigningKey(key).parse(token);
  }

  Object other(Parser parser, String text) {
    return parser.parse(text);
  }

  interface Parser {
    Object parse(String text);
  }
}
"#,
    );
}

#[test]
fn jwt_decoded_after_verification() {
    example(
        "jwt-without-verification",
        r"
import com.auth0.jwt.JWT;
import com.auth0.jwt.algorithms.Algorithm;

class Verified {
  String kid(String token) {
    return JWT.decode(token).getKeyId();
  }

  String user(String token, Algorithm algorithm) {
    return JWT.require(algorithm).build().verify(token).getSubject();
  }
}
",
    );
}
