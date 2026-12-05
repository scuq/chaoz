//! The time-based one-time password of RFC 6238: HMAC-SHA1, six digits, a step of 30 seconds.
//! These are the values that the authenticator apps use.

use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;

/// The seconds of one step.
pub const STEP_SECONDS: u64 = 30;
/// The length of a new secret, in bytes.
pub const SECRET_LEN: usize = 20;

/// The step of a time in seconds since 1970.
pub fn step(unix_seconds: u64) -> u64 {
    unix_seconds / STEP_SECONDS
}

/// The code of one step, as six digits.
pub fn code(secret: &[u8], step: u64) -> String {
    let mut mac = Hmac::<Sha1>::new_from_slice(secret).expect("HMAC takes a key of each length");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let at = (hash[19] & 0x0f) as usize;
    let number = u32::from_be_bytes([hash[at] & 0x7f, hash[at + 1], hash[at + 2], hash[at + 3]]);
    format!("{:06}", number % 1_000_000)
}

/// Checks a code against the step of now and the steps before and after it. A step that is not
/// after `last_step` is refused, so that a code works one time only. Gives the step of the code.
pub fn verify(secret: &[u8], text: &str, unix_seconds: u64, last_step: u64) -> Option<u64> {
    let text = text.trim();
    if text.len() != 6 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let now = step(unix_seconds);
    // Each step is compared, also after a match, so that the time does not show the step.
    let mut found = None;
    for s in [now.saturating_sub(1), now, now + 1] {
        let same = bool::from(subtle::ConstantTimeEq::ct_eq(code(secret, s).as_bytes(), text.as_bytes()));
        if same && s > last_step && found.is_none() {
            found = Some(s);
        }
    }
    found
}

/// The secret as the text that a user types into an authenticator app.
pub fn secret_text(secret: &[u8]) -> String {
    BASE32_NOPAD.encode(secret)
}

/// The address that an authenticator app reads from a QR code.
pub fn uri(issuer: &str, account: &str, secret: &[u8]) -> String {
    let mut url = url::Url::parse("otpauth://totp/").expect("a valid address");
    url.set_path(&format!("{issuer}:{account}"));
    url.query_pairs_mut().append_pair("secret", &secret_text(secret)).append_pair("issuer", issuer);
    url.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_codes_are_the_codes_of_rfc_6238() {
        let secret = b"12345678901234567890";
        // The RFC gives eight digits; the six digits are the end of them.
        assert_eq!(code(secret, step(59)), "287082");
        assert_eq!(code(secret, step(1111111109)), "081804");
        assert_eq!(code(secret, step(20000000000)), "353130");
        assert_eq!(secret_text(secret), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert!(uri("chaoz", "alice", secret).starts_with("otpauth://totp/chaoz:alice?secret=GEZDGNBV"));
    }

    #[test]
    fn a_code_works_one_time_and_near_its_step() {
        let secret = b"12345678901234567890";
        let now = 1_000_000 * STEP_SECONDS;
        let s = step(now);
        assert_eq!(verify(secret, &code(secret, s), now, 0), Some(s));
        assert_eq!(verify(secret, &code(secret, s - 1), now, 0), Some(s - 1), "the clock of the phone is late");
        assert_eq!(verify(secret, &code(secret, s + 1), now, 0), Some(s + 1));
        assert_eq!(verify(secret, &code(secret, s - 2), now, 0), None, "too old");
        assert_eq!(verify(secret, &code(secret, s), now, s), None, "used before");
        assert_eq!(verify(secret, "12345", now, 0), None);
        assert_eq!(verify(secret, "abcdef", now, 0), None);
    }
}
