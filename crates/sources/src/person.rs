//! The person that this program runs for, as Windows writes them: `S-1-5-21-…`. Their pipe and their part of the Recycle Bin
//! go by it.
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetLengthSid, GetTokenInformation, PSID, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{PWSTR, Result};

struct Token(HANDLE);
impl Drop for Token {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// As Windows compares them.
pub(crate) fn number() -> Result<Vec<u8>> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let token = Token(token);
        let mut size = 0;
        let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut size);
        // Eight bytes each, because that is how it has to lie.
        let mut all = vec![0u64; (size as usize).div_ceil(8)];
        GetTokenInformation(token.0, TokenUser, Some(all.as_mut_ptr() as _), size, &mut size)?;
        let sid = (*(all.as_ptr() as *const TOKEN_USER)).User.Sid;
        Ok(std::slice::from_raw_parts(sid.0 as *const u8, GetLengthSid(sid) as usize).to_vec())
    }
}

pub(crate) fn person() -> Result<String> {
    let number = number()?;
    unsafe {
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(PSID(number.as_ptr() as _), &mut text)?;
        let written = text.to_string().unwrap_or_default();
        LocalFree(Some(HLOCAL(text.0 as _)));
        Ok(written)
    }
}
