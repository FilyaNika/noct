use argon2::password_hash::{rand_core::{OsRng, RngCore}, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use sha2::{Digest, Sha256};

pub const SESSION_SECS: i64 = 7 * 24 * 3600;
pub fn hash(pass: &str) -> Option<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default().hash_password(pass.as_bytes(), &salt).ok().map(|h| h.to_string())
}
pub fn verify(pass: &str, stored: &str) -> bool {
    PasswordHash::new(stored).map_or(false, |h| Argon2::default().verify_password(pass.as_bytes(), &h).is_ok())
}
pub fn token() -> String {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}
// в базе лежит только отпечаток токена
pub fn digest(token: &str) -> String { Sha256::digest(token.as_bytes()).iter().map(|x| format!("{x:02x}")).collect() }
