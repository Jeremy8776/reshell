//! Texts that nobody can guess, and the mark of one that says nothing about it (PKCE, RFC 7636).
use windows::Win32::Security::Cryptography::{
    BCRYPT_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom, BCryptHash,
};

/// 32 bytes by chance, as a text. `None`: Windows has none for us, and then nobody may sign in.
pub fn fresh() -> Option<String> {
    let mut b = [0; 32];
    // SAFETY: Windows fills what it is given.
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().ok()?;
    Some(letters(&b))
}

/// The mark of a text, which can be shown before the text itself is.
pub fn challenge(of: &str) -> Option<String> {
    mark(of.as_bytes())
}

/// SHA-256, as a text.
pub fn mark(of: &[u8]) -> Option<String> {
    let mut out = [0; 32];
    // SAFETY: Windows reads one and fills the other. The handle is one that is always there.
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, of, &mut out) }.ok().ok()?;
    Some(letters(&out))
}

/// Base64 for addresses, without the signs at its end.
fn letters(b: &[u8]) -> String {
    const ALL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for three in b.chunks(3) {
        let get = |i: usize| three.get(i).copied().unwrap_or(0) as usize;
        let n = get(0) << 16 | get(1) << 8 | get(2);
        for i in 0..=three.len() {
            out.push(ALL[n >> (18 - 6 * i) & 63] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_is_the_one_of_the_standard() {
        // The example in appendix B of RFC 7636.
        let mark = challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap();
        assert_eq!(mark, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!([letters(b"a"), letters(b"ab"), letters(b"")], ["YQ", "YWI", ""]);
        let (a, b) = (fresh().unwrap(), fresh().unwrap());
        assert!(a != b && a.len() == 43);
    }
}
