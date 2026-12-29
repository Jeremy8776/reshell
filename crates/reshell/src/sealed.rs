//! Secrets as Windows encrypts them for this account, and as they stand in a file.
//!
//! Invariants:
//! - Each is tied to a text, and opens only with the very same one. So it cannot be moved to where somebody else gets it.
//! - Nothing here is printed, and no message has any of it.
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::{PCWSTR, w};

pub fn hex(sealed: &[u8]) -> String {
    sealed.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn bytes(hex: &str) -> Option<Vec<u8>> {
    let hex = hex.as_bytes();
    let one = |two: &[u8]| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok();
    if hex.len() % 2 == 1 { None } else { hex.chunks(2).map(one).collect() }
}

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
}

/// Take over what Windows made. It is wiped before it goes back, because it can be the secret itself.
fn taken(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    // SAFETY: Windows says how long it is, and it is ours to free.
    unsafe {
        let made = std::slice::from_raw_parts_mut(b.pbData, b.cbData as usize);
        let out = made.to_vec();
        for v in made {
            std::ptr::write_volatile(v, 0);
        }
        LocalFree(Some(HLOCAL(b.pbData as _)));
        out
    }
}

pub fn seal(text: &str, tie: &[u8]) -> Option<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let (text, tie) = (blob(text.as_bytes()), blob(tie));
    let what: PCWSTR = w!("Reshell");
    // SAFETY: Windows only reads both, and they live until it is done.
    let done =
        unsafe { CryptProtectData(&text, what, Some(&tie), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
    done.ok().map(|_| taken(out))
}

pub fn open(sealed: &[u8], tie: &[u8]) -> Option<String> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let (sealed, tie) = (blob(sealed), blob(tie));
    // SAFETY: as above.
    let done = unsafe {
        CryptUnprotectData(&sealed, None, Some(&tie), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
    };
    done.ok().and_then(|_| String::from_utf8(taken(out)).ok())
}
