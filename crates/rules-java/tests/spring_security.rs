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
