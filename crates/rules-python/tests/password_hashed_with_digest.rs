mod common;

use common::example;

#[test]
fn password_hashed_with_digest() {
    example(
        "password-hashed-with-digest",
        r#"
import hashlib

def store(user, password, salt):
    user.hash = hashlib.sha256(password.encode()).hexdigest()  # want "this password is hashed with a fast general-purpose hash"
    user.legacy = hashlib.md5(f"{salt}{user.password}".encode()).hexdigest()  # want "this password is hashed with a fast general-purpose hash"
    digest = hashlib.sha512()
    digest.update(salt + newPassword)  # want "this password is hashed with a fast general-purpose hash"
    other = hashlib.new("sha256", password.encode())  # want "this password is hashed with a fast general-purpose hash"
    return digest, other

def fine(user, password, data, salt):
    good = hashlib.scrypt(password.encode(), salt=salt, n=2**14, r=8, p=1)
    tag = hashlib.sha256(data).hexdigest()
    hint = hashlib.sha256(get_password_hint(user).encode()).hexdigest()
    key = hashlib.md5(password.encode(), usedforsecurity=False).hexdigest()
    password_length = len(password)
    sized = hashlib.sha256(str(user.id).encode()).hexdigest()
    return good, tag, hint, key, password_length, sized

class LegacyMD5Hasher(BasePasswordHasher):
    def encode(self, password, salt):
        return hashlib.md5((salt + password).encode()).hexdigest()
"#,
    );
}
