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

#[test]
fn jwt_secret_in_code() {
    example(
        "jwt-secret-in-code",
        r#"
import com.auth0.jwt.algorithms.Algorithm;
import io.jsonwebtoken.Jwts;
import io.jsonwebtoken.SignatureAlgorithm;
import io.jsonwebtoken.io.Decoders;
import io.jsonwebtoken.security.Keys;
import java.nio.charset.StandardCharsets;
import javax.crypto.SecretKey;

class TokenKeys {
  private static final String SECRET = "my-super-secret-signing-key-0123456789";
  private final String fromConfig;

  TokenKeys(String fromConfig) {
    this.fromConfig = fromConfig;
  }

  Algorithm auth0() {
    return Algorithm.HMAC256("change-me-please"); // want "this token secret is written in the code"
  }

  SecretKey jjwt() {
    return Keys.hmacShaKeyFor(SECRET.getBytes(StandardCharsets.UTF_8)); // want "this token secret is written in the code"
  }

  SecretKey decoded() {
    return Keys.hmacShaKeyFor(Decoders.BASE64.decode("c2VjcmV0LXNlY3JldC1zZWNyZXQtc2VjcmV0")); // want "this token secret is written in the code"
  }

  String legacy() {
    return Jwts.builder().setSubject("a").signWith(SignatureAlgorithm.HS256, SECRET).compact(); // want "this token secret is written in the code"
  }

  Algorithm configured() {
    return Algorithm.HMAC256(fromConfig);
  }

  SecretKey generated() {
    return Keys.hmacShaKeyFor(System.getenv("JWT_SECRET").getBytes(StandardCharsets.UTF_8));
  }
}
"#,
    );
}

#[test]
fn request_parameters_populate_bean() {
    example(
        "request-parameters-populate-bean",
        r#"
import java.util.Map;
import javax.servlet.http.HttpServletRequest;
import org.apache.commons.beanutils.BeanUtils;
import org.apache.commons.beanutils.BeanUtilsBean;

class Profiles {
  void update(Object user, HttpServletRequest request) throws Exception {
    BeanUtils.populate(user, request.getParameterMap()); // want "every parameter of the request is copied into the bean"
    Map<String, String[]> params = request.getParameterMap();
    BeanUtilsBean.getInstance().populate(user, params); // want "every parameter of the request is copied into the bean"
    BeanUtils.populate(user, Map.of("name", request.getParameter("name")));
  }
}
"#,
    );
}

#[test]
fn upload_without_limits() {
    example(
        "upload-without-limits",
        r#"
import org.apache.commons.fileupload.disk.DiskFileItemFactory;
import org.apache.commons.fileupload.servlet.ServletFileUpload;

class Uploads {
  ServletFileUpload open() {
    ServletFileUpload upload = new ServletFileUpload(new DiskFileItemFactory()); // want "this upload has no limit on the number of parts"
    upload.setSizeMax(-1); // want "`-1` turns this upload limit off"
    upload.setFileSizeMax(10_000_000);
    return upload;
  }
}
"#,
    );
    example(
        "upload-without-limits",
        r"
import org.apache.commons.fileupload.disk.DiskFileItemFactory;
import org.apache.commons.fileupload.servlet.ServletFileUpload;

class LimitedUploads {
  ServletFileUpload open() {
    ServletFileUpload upload = new ServletFileUpload(new DiskFileItemFactory());
    upload.setFileCountMax(20);
    upload.setSizeMax(50_000_000);
    return upload;
  }
}
",
    );
}
